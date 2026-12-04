use crate::audio::AudioController;
use crate::supervise::{spawn_supervised, LockExt};
use crate::collectors::{
    discover_boards_on_lan, execute_shortcut, DetailMode, PawnIOCpuTempReader, PingWatcher, Sampler,
};
use crate::config::{
    is_autostart_enabled, load_config, save_config, set_autostart_enabled, AgentConfig,
    BoardDiag, BoardSettings, DaemonSnapshot, DiscoveredBoard, FwOtaStatus, LivePreview,
    DEFAULT_BOARD_PORT, IPC_PORT,
};
use crate::fw_ota::{find_bundled_firmware, sha256_hex};
use crate::media::MediaWatcher;
use crate::weather::{search_cities_open_meteo, WeatherWatcher};

use base64::Engine;
use serde_json::json;
use std::env;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub struct DaemonShared {
    pub cfg: Mutex<AgentConfig>,
    pub connected: AtomicBool,
    pub active_target: Mutex<String>,
    pub discovered: Mutex<Vec<DiscoveredBoard>>,
    pub preview: Mutex<LivePreview>,
    pub board_diag: Mutex<BoardDiag>,
    pub fw_ota: Mutex<FwOtaStatus>,
    pub detail_req: Mutex<Option<(DetailMode, Instant)>>,
    pub pending_board_push: AtomicBool,
    pub pending_fw_ota: AtomicBool,
    pub pending_prev_token: Mutex<Option<String>>,
    pub pending_power_mode: Mutex<Option<String>>,
    pub force_reconnect: AtomicBool,
    pub stop_flag: AtomicBool,
    pub ui_child: Mutex<Option<Child>>,
}

impl DaemonShared {
    pub fn new(initial: AgentConfig) -> Arc<Self> {
        let tgt = initial.board_target.clone();
        Arc::new(Self {
            cfg: Mutex::new(initial),
            connected: AtomicBool::new(false),
            active_target: Mutex::new(tgt),
            discovered: Mutex::new(Vec::new()),
            preview: Mutex::new(LivePreview::default()),
            board_diag: Mutex::new(BoardDiag::default()),
            fw_ota: Mutex::new(FwOtaStatus {
                state: "idle".into(),
                pct: 0,
                message: String::new(),
            }),
            detail_req: Mutex::new(None),
            pending_board_push: AtomicBool::new(false),
            pending_fw_ota: AtomicBool::new(false),
            pending_prev_token: Mutex::new(None),
            pending_power_mode: Mutex::new(None),
            force_reconnect: AtomicBool::new(false),
            stop_flag: AtomicBool::new(false),
            ui_child: Mutex::new(None),
        })
    }

    pub fn request_power_mode(&self, mode: &str) {
        *self.pending_power_mode.lock_ok() = Some(mode.to_string());
    }

    pub fn open_settings_window(&self) {
        let mut guard = self.ui_child.lock_ok();
        if let Some(ref mut child) = *guard {
            if let Ok(None) = child.try_wait() {
                // La finestra Impostazioni e' gia' aperta
                return;
            }
        }
        if let Ok(exe) = env::current_exe() {
            if let Ok(child) = Command::new(exe).arg("--settings").spawn() {
                *guard = Some(child);
            }
        }
    }
}

pub fn ipc_request(req: &serde_json::Value) -> Option<serde_json::Value> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, IPC_PORT));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(350)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(4500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1000)));
    let mut line = serde_json::to_string(req).ok()?;
    line.push('\n');
    stream.write_all(line.as_bytes()).ok()?;
    stream.flush().ok()?;

    let mut reader = BufReader::new(stream);
    let mut resp = String::new();
    reader.read_line(&mut resp).ok()?;
    serde_json::from_str(resp.trim()).ok()
}

pub const DAEMON_UI_GEN: i64 = 2;

pub fn is_daemon_running() -> bool {
    ipc_request(&json!({"op": "ping"}))
        .and_then(|v| v.get("ok").and_then(|b| b.as_bool()))
        .unwrap_or(false)
}

fn own_exe_path() -> String {
    env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Decide se l'agent in esecuzione (risposta al ping IPC) va sostituito da questo eseguibile:
/// versione diversa, percorso diverso (per esempio la build di sviluppo al posto di quella
/// installata) o generazione UI vecchia. Un agent vecchio che non riporta versione e percorso
/// viene sempre sostituito.
pub fn running_daemon_is_other(resp: &serde_json::Value, my_version: &str, my_exe: &str) -> bool {
    let gen = resp.get("ui_gen").and_then(|v| v.as_i64()).unwrap_or(0);
    let ver = resp.get("version").and_then(|v| v.as_str()).unwrap_or("");
    let exe = resp.get("exe").and_then(|v| v.as_str()).unwrap_or("");
    gen < DAEMON_UI_GEN || ver != my_version || !exe.eq_ignore_ascii_case(my_exe)
}

/// Se e' in esecuzione un altro agent (versione o percorso diversi), lo chiude e aspetta che
/// liberi la porta IPC, cosi' il nuovo eseguibile sostituisce subito sia il tray sia la UI.
/// Restituisce true se e' gia' in esecuzione proprio questo agent.
pub fn stop_legacy_daemon_if_needed() -> bool {
    if let Some(resp) = ipc_request(&json!({"op": "ping"})) {
        if running_daemon_is_other(&resp, env!("CARGO_PKG_VERSION"), &own_exe_path()) {
            let _ = ipc_request(&json!({"op": "quit"}));
            for _ in 0..40 {
                thread::sleep(Duration::from_millis(80));
                if !is_daemon_running() {
                    break;
                }
            }
            return false;
        }
        return true;
    }
    false
}

fn parse_target_sockaddr(target: &str) -> Option<SocketAddr> {
    if let Ok(sa) = target.parse::<SocketAddr>() {
        return Some(sa);
    }
    let (host, port_s) = target.rsplit_once(':').unwrap_or((target, "7777"));
    let port: u16 = port_s.parse().unwrap_or(DEFAULT_BOARD_PORT);
    use std::net::ToSocketAddrs;
    (host, port).to_socket_addrs().ok()?.find(|a| a.is_ipv4())
}

fn interval_from_idx(idx: i32) -> f64 {
    match idx {
        1 => 1.0,
        2 => 2.0,
        _ => 0.5,
    }
}

fn format_board_cfg_cmd(
    b: &BoardSettings,
    cpu_temp: bool,
    token: &str,
    prev_token: Option<&str>,
) -> String {
    let mut obj = json!({
        "cmd": "set_board_cfg",
        "token": token,
        "lan_token": token,
        "theme": b.theme,
        "accent": b.accent,
        "lang": b.lang,
        "brightness": b.brightness,
        "auto_ambient": b.auto_ambient,
        "warn_temp_c": b.warn_temp_c,
        "interval_idx": b.interval_idx,
        "cpu_temp": cpu_temp,
        "flip_180": b.flip_180,
        "user1_mic": b.user1_mic,
        "night_enabled": b.night_enabled,
        "night_start_min": b.night_start_min,
        "night_end_min": b.night_end_min,
        "night_brightness": b.night_brightness,
        "gaming_auto_open": b.gaming_auto_open,
        "gaming_full_bright": b.gaming_full_bright,
        "gaming_fps_window": b.gaming_fps_window,
    });
    if let Some(pt) = prev_token {
        obj["prev_token"] = json!(pt);
    }
    obj.to_string()
}

pub fn start_daemon_threads(open_ui_on_start: bool) -> Option<Arc<DaemonShared>> {
    // L'agent appena chiuso puo' metterci un attimo a liberare la porta: si riprova per 3 s
    let ipc_addr = SocketAddr::from((Ipv4Addr::LOCALHOST, IPC_PORT));
    let mut ipc_listener = None;
    for _ in 0..30 {
        if let Ok(l) = TcpListener::bind(ipc_addr) {
            ipc_listener = Some(l);
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let ipc_listener = ipc_listener?;

    let initial_cfg = load_config();
    let shared = DaemonShared::new(initial_cfg.clone());

    let media = Arc::new(MediaWatcher::new());
    let weather = Arc::new(WeatherWatcher::new(initial_cfg.weather_location()));
    let audio = Arc::new(AudioController::new());
    let ping = Arc::new(PingWatcher::new());
    let cpu_temp = Arc::new(PawnIOCpuTempReader::new());
    cpu_temp.set_enabled(initial_cfg.cpu_temp);

    // 1. Thread IPC locale (127.0.0.1:18765) per dialogare con la finestra nativa Settings
    {
        let sh = Arc::clone(&shared);
        let wx = Arc::clone(&weather);
        let aud = Arc::clone(&audio);
        let med = Arc::clone(&media);
        let ctemp = Arc::clone(&cpu_temp);

        spawn_supervised("ipc", move || {
            for incoming in ipc_listener.incoming() {
                let Ok(stream) = incoming else { continue };
                let sh2 = Arc::clone(&sh);
                let wx2 = Arc::clone(&wx);
                let aud2 = Arc::clone(&aud);
                let med2 = Arc::clone(&med);
                let ct2 = Arc::clone(&ctemp);

                thread::spawn(move || {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                    let mut reader = BufReader::new(&stream);
                    let mut line = String::new();
                    if reader.read_line(&mut line).is_err() {
                        return;
                    }
                    let Ok(req) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
                        return;
                    };
                    let op = req.get("op").and_then(|v| v.as_str()).unwrap_or("");
                    let reply = match op {
                        "ping" => json!({
                            "ok": true,
                            "ui_gen": DAEMON_UI_GEN,
                            "version": env!("CARGO_PKG_VERSION"),
                            "exe": own_exe_path(),
                        }),
                        "open_settings" => {
                            sh2.open_settings_window();
                            json!({"ok": true})
                        }
                        "get_snapshot" => {
                            let snap = DaemonSnapshot {
                                connected: sh2.connected.load(Ordering::Relaxed),
                                active_target: sh2.active_target.lock_ok().clone(),
                                autostart: is_autostart_enabled(),
                                cfg: sh2.cfg.lock_ok().clone(),
                                discovered: sh2.discovered.lock_ok().clone(),
                                preview: sh2.preview.lock_ok().clone(),
                                board_diag: sh2.board_diag.lock_ok().clone(),
                                bundled_fw_available: find_bundled_firmware().is_some(),
                                bundled_fw_version: env!("CARGO_PKG_VERSION").to_string(),
                                fw_ota: sh2.fw_ota.lock_ok().clone(),
                            };
                            json!({"ok": true, "snapshot": snap})
                        }
                        "install_firmware" => {
                            if !sh2.connected.load(Ordering::Relaxed) {
                                *sh2.fw_ota.lock_ok() = FwOtaStatus {
                                    state: "error".into(),
                                    pct: 0,
                                    message: "Board non connessa".into(),
                                };
                                json!({"ok": false, "err": "not_connected"})
                            } else if find_bundled_firmware().is_none() {
                                *sh2.fw_ota.lock_ok() = FwOtaStatus {
                                    state: "error".into(),
                                    pct: 0,
                                    message: "Binario ARM firmware/dist/desk_panel non trovato".into(),
                                };
                                json!({"ok": false, "err": "no_firmware"})
                            } else {
                                *sh2.fw_ota.lock_ok() = FwOtaStatus {
                                    state: "sending".into(),
                                    pct: 0,
                                    message: "Preparazione invio firmware...".into(),
                                };
                                sh2.pending_fw_ota.store(true, Ordering::Relaxed);
                                json!({"ok": true})
                            }
                        }
                        "update_pc_cfg" => {
                            if let Some(autostart) = req.get("autostart").and_then(|v| v.as_bool()) {
                                set_autostart_enabled(autostart);
                            }
                            if let Some(new_cfg_val) = req.get("cfg") {
                                if let Ok(mut new_cfg) = serde_json::from_value::<AgentConfig>(new_cfg_val.clone()) {
                                    new_cfg.normalize();
                                    let (target_changed, token_changed, prev_tok, wx_loc, cpu_t) = {
                                        let mut cur = sh2.cfg.lock_ok();
                                        let t_ch = cur.board_target != new_cfg.board_target
                                            || cur.auto_discover != new_cfg.auto_discover;
                                        let tok_ch = cur.lan_token != new_cfg.lan_token;
                                        let p_tok = cur.lan_token.clone();
                                        new_cfg.board = cur.board.clone();
                                        // Una finestra aperta prima della migrazione non deve cancellare
                                        // le coordinate appena trovate per la stessa citta'
                                        if new_cfg.city_lat.is_none()
                                            && new_cfg.city.eq_ignore_ascii_case(&cur.city)
                                        {
                                            new_cfg.city_admin1 = cur.city_admin1.clone();
                                            new_cfg.city_country = cur.city_country.clone();
                                            new_cfg.city_lat = cur.city_lat;
                                            new_cfg.city_lon = cur.city_lon;
                                        }
                                        *cur = new_cfg.clone();
                                        save_config(&cur);
                                        (t_ch, tok_ch, p_tok, cur.weather_location(), cur.cpu_temp)
                                    };
                                    wx2.set_location(wx_loc);
                                    ct2.set_enabled(cpu_t);
                                    if token_changed {
                                        *sh2.pending_prev_token.lock_ok() = Some(prev_tok);
                                        sh2.pending_board_push.store(true, Ordering::Relaxed);
                                    }
                                    if target_changed {
                                        sh2.force_reconnect.store(true, Ordering::Relaxed);
                                    }
                                }
                            }
                            json!({"ok": true})
                        }
                        "power_ctl" => {
                            if let Some(mode) = req.get("mode").and_then(|v| v.as_str()) {
                                sh2.request_power_mode(mode);
                            }
                            json!({"ok": true})
                        }
                        "push_board_cfg" => {
                            if let Some(b_val) = req.get("board") {
                                if let Ok(b_cfg) = serde_json::from_value::<BoardSettings>(b_val.clone()) {
                                    let mut cur = sh2.cfg.lock_ok();
                                    cur.board = b_cfg;
                                    cur.normalize();
                                    cur.interval = interval_from_idx(cur.board.interval_idx);
                                    if let Some(ct) = req.get("cpu_temp").and_then(|v| v.as_bool()) {
                                        cur.cpu_temp = ct;
                                        ct2.set_enabled(ct);
                                    }
                                    save_config(&cur);
                                    sh2.pending_board_push.store(true, Ordering::Relaxed);
                                }
                            }
                            json!({"ok": true})
                        }
                        "discover_now" => {
                            let found = discover_boards_on_lan(DEFAULT_BOARD_PORT, 350);
                            *sh2.discovered.lock_ok() = found.clone();
                            json!({"ok": true, "boards": found})
                        }
                        "search_city" => {
                            let q = req.get("q").and_then(|v| v.as_str()).unwrap_or("");
                            let results = search_cities_open_meteo(q);
                            json!({"ok": true, "results": results})
                        }
                        "test_shortcut" => {
                            let sc_id = req.get("id").and_then(|v| v.as_str()).unwrap_or("");
                            let cfg_snap = if let Some(c_val) = req.get("cfg") {
                                serde_json::from_value::<AgentConfig>(c_val.clone())
                                    .unwrap_or_else(|_| sh2.cfg.lock_ok().clone())
                            } else {
                                sh2.cfg.lock_ok().clone()
                            };
                            execute_shortcut(sc_id, &cfg_snap, &aud2, &med2);
                            json!({"ok": true})
                        }
                        "quit" => {
                            sh2.stop_flag.store(true, Ordering::Relaxed);
                            json!({"ok": true})
                        }
                        _ => json!({"ok": false}),
                    };
                    if let Ok(mut out) = serde_json::to_string(&reply) {
                        out.push('\n');
                        let mut w = &stream;
                        let _ = w.write_all(out.as_bytes());
                    }
                });
            }
        });
    }

    // 2. Thread principale di campionamento + connessione TCP + Auto-Discovery UDP
    {
        let sh = Arc::clone(&shared);
        spawn_supervised("invio", move || {
            let mut sampler = Sampler::new();
            let mut sock: Option<TcpStream> = None;
            let mut rx_buf: Vec<u8> = Vec::with_capacity(2048);
            let mut next_conn_try = Instant::now();
            let mut last_discover = Instant::now() - Duration::from_secs(10);

            while !sh.stop_flag.load(Ordering::Relaxed) {
                let tick_start = Instant::now();

                if sh.force_reconnect.swap(false, Ordering::Relaxed) {
                    sock = None;
                    sh.connected.store(false, Ordering::Relaxed);
                    rx_buf.clear();
                    next_conn_try = Instant::now();
                }

                // Citta' senza coordinate (configurazione vecchia o scelta dalla board): il meteo
                // l'ha cercata per nome, ora si salvano regione, paese e coordinate
                if let Some(found) = weather.take_resolved() {
                    let mut g = sh.cfg.lock_ok();
                    if g.city_lat.is_none() {
                        g.set_city_from(&found);
                        save_config(&g);
                    }
                }

                let cfg_snap = sh.cfg.lock_ok().clone();
                let detail_mode = {
                    let mut dr = sh.detail_req.lock_ok();
                    if let Some((mode, at)) = *dr {
                        if at.elapsed() > Duration::from_secs(300) {
                            *dr = None;
                            DetailMode::None
                        } else {
                            mode
                        }
                    } else {
                        DetailMode::None
                    }
                };
                let pkt = sampler.sample(
                    &cfg_snap,
                    &media,
                    &weather,
                    &audio,
                    &cpu_temp,
                    &ping,
                    detail_mode,
                );

                // Aggiorna anteprima live per la finestra Settings
                {
                    let mut pv = sh.preview.lock_ok();
                    pv.cpu_load = pkt.cpu.load;
                    pv.cpu_temp = pkt.cpu.temp;
                    pv.ram_used_gb = pkt.ram.used_gb;
                    pv.ram_total_gb = pkt.ram.total_gb;
                    if let Some(ref g) = pkt.gpu {
                        pv.gpu_name = g.name.clone();
                        pv.gpu_load = g.load;
                        pv.gpu_temp = g.temp;
                        pv.gpu_power_w = g.power_w;
                        pv.vram_used_gb = g.vram_used_mb.map(|m| (m as f32 / 102.4).round() / 10.0);
                        pv.vram_total_gb = g.vram_total_mb.map(|m| (m as f32 / 102.4).round() / 10.0);
                    }
                    pv.net_down_kbps = pkt.net.down_kbps;
                    pv.net_up_kbps = pkt.net.up_kbps;
                    pv.ping_ms = pkt.net.ping_ms;
                    if let Some(ref w) = pkt.weather {
                        pv.weather_city = w.city.clone();
                        pv.weather_temp = Some(w.temp);
                        pv.weather_summary = format!("{} · {:.1}°C", w.city, w.temp);
                    }
                    pv.gaming = pkt.gaming.clone();
                }

                // Gestione connessione TCP + Auto-Discovery Wi-Fi/LAN
                if sock.is_none() && Instant::now() >= next_conn_try {
                    // Strade da provare: quelle della board trovata (Wi-Fi, poi USB) e, come ripiego,
                    // l'ultimo indirizzo che ha funzionato
                    let mut candidates: Vec<(String, bool)> = Vec::new();

                    if cfg_snap.auto_discover && last_discover.elapsed() >= Duration::from_secs(3) {
                        last_discover = Instant::now();
                        let found = discover_boards_on_lan(DEFAULT_BOARD_PORT, 400);
                        if let Some(best) = found.first() {
                            candidates.extend(best.all_addrs().into_iter().map(|a| (a, true)));
                        }
                        *sh.discovered.lock_ok() = found;
                    }
                    if !candidates.iter().any(|(a, _)| *a == cfg_snap.board_target) {
                        candidates.push((cfg_snap.board_target.clone(), false));
                    }

                    let mut connected_to: Option<(TcpStream, String, bool)> = None;
                    let mut any_addr = false;
                    for (cand, from_disc) in &candidates {
                        let Some(sa) = parse_target_sockaddr(cand) else { continue };
                        any_addr = true;
                        if let Ok(s) = TcpStream::connect_timeout(&sa, Duration::from_millis(1200)) {
                            connected_to = Some((s, cand.clone(), *from_disc));
                            break;
                        }
                    }

                    if !any_addr {
                        next_conn_try = Instant::now() + Duration::from_secs(3);
                    } else if let Some((s, candidate, from_discovery)) = connected_to {
                        let _ = s.set_nodelay(true);
                        let _ = s.set_write_timeout(Some(Duration::from_millis(1500)));
                        let _ = s.set_nonblocking(true);
                        media.request_art_resend();
                        sh.pending_board_push.store(true, Ordering::Relaxed);
                        // Ricorda la board trovata dalla ricerca: e' il ripiego se la prossima ricerca fallisce
                        if from_discovery && cfg_snap.board_target != candidate {
                            let mut g = sh.cfg.lock_ok();
                            g.board_target = candidate.clone();
                            save_config(&g);
                        }
                        *sh.active_target.lock_ok() = candidate;
                        sh.connected.store(true, Ordering::Relaxed);
                        *sh.board_diag.lock_ok() = BoardDiag::default();
                        rx_buf.clear();
                        sock = Some(s);
                    } else {
                        next_conn_try = Instant::now() + Duration::from_secs(2);
                    }
                }

                if let Some(mut s) = sock.take() {
                    let mut io_ok = true;

                    // Se ci sono modifiche alle impostazioni board fatte da PC, inviale subito!
                    if sh.pending_board_push.swap(false, Ordering::Relaxed) {
                        let cur = sh.cfg.lock_ok().clone();
                        let prev_tok = sh.pending_prev_token.lock_ok().take();
                        let mut cmd_line = format_board_cfg_cmd(
                            &cur.board,
                            cur.cpu_temp,
                            &cur.lan_token,
                            prev_tok.as_deref(),
                        );
                        cmd_line.push('\n');
                        let _ = s.set_nonblocking(false);
                        if s.write_all(cmd_line.as_bytes()).is_err() {
                            io_ok = false;
                            *sh.pending_prev_token.lock_ok() = prev_tok;
                            sh.pending_board_push.store(true, Ordering::Relaxed);
                        }
                        let _ = s.set_nonblocking(true);
                    }

                    // Eventuali comandi rapidi StandBy / Buio / Sveglia (da Tray o da Win+L / Monitor PC)
                    if io_ok {
                        let pmode = sh.pending_power_mode.lock_ok().take();
                        if let Some(mode) = pmode {
                            let tok = sh.cfg.lock_ok().lan_token.clone();
                            let mut cmd_line = json!({
                                "cmd": "power_ctl",
                                "token": tok,
                                "power_mode": mode,
                            })
                            .to_string();
                            cmd_line.push('\n');
                            let _ = s.set_nonblocking(false);
                            if s.write_all(cmd_line.as_bytes()).is_err() {
                                io_ok = false;
                                *sh.pending_power_mode.lock_ok() = Some(mode);
                            }
                            let _ = s.set_nonblocking(true);
                        }
                    }

                    if io_ok {
                        if let Ok(mut json_line) = serde_json::to_string(&pkt) {
                            let sent_art_id = pkt
                                .media
                                .as_ref()
                                .and_then(|m| m.art_b64.as_ref().map(|_| m.art_id))
                                .unwrap_or(0);
                            json_line.push('\n');
                            let _ = s.set_nonblocking(false);
                            if s.write_all(json_line.as_bytes()).is_ok() {
                                if sent_art_id > 0 {
                                    media.ack_art_sent(sent_art_id);
                                }
                            } else {
                                io_ok = false;
                            }
                            let _ = s.set_nonblocking(true);
                        }
                    }

                    // Eventuale aggiornamento firmware OTA richiesto dalla pagina Board
                    if io_ok && sh.pending_fw_ota.swap(false, Ordering::Relaxed) {
                        let tok = sh.cfg.lock_ok().lan_token.clone();
                        io_ok = stream_firmware_ota(
                            &mut s,
                            &tok,
                            &sh,
                            &mut rx_buf,
                            &media,
                            &audio,
                            &weather,
                            &cpu_temp,
                        );
                    }

                    // Leggi eventuali comandi inviati dalla board (non bloccante)
                    if io_ok {
                        let mut tmp = [0u8; 1024];
                        loop {
                            match s.read(&mut tmp) {
                                Ok(0) => {
                                    io_ok = false;
                                    break;
                                }
                                Ok(n) => {
                                    rx_buf.extend_from_slice(&tmp[..n]);
                                    while let Some(pos) = rx_buf.iter().position(|&b| b == b'\n') {
                                        let raw_line: Vec<u8> = rx_buf.drain(..=pos).collect();
                                        let txt = String::from_utf8_lossy(&raw_line);
                                        if let Ok(cmd) = serde_json::from_str::<serde_json::Value>(txt.trim()) {
                                            handle_board_cmd(
                                                &cmd,
                                                &sh,
                                                &media,
                                                &audio,
                                                &weather,
                                                &cpu_temp,
                                            );
                                        }
                                    }
                                }
                                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                                Err(_) => {
                                    io_ok = false;
                                    break;
                                }
                            }
                        }
                    }

                    if io_ok {
                        sock = Some(s);
                    } else {
                        sh.connected.store(false, Ordering::Relaxed);
                        *sh.detail_req.lock_ok() = None;
                        *sh.board_diag.lock_ok() = BoardDiag::default();
                        rx_buf.clear();
                        next_conn_try = Instant::now() + Duration::from_secs(1);
                    }
                }

                let interval_dur = Duration::from_secs_f64(sh.cfg.lock_ok().interval.clamp(0.2, 5.0));
                while tick_start.elapsed() < interval_dur {
                    if sh.stop_flag.load(Ordering::Relaxed)
                        || sh.force_reconnect.load(Ordering::Relaxed)
                        || sh.pending_board_push.load(Ordering::Relaxed)
                        || sh.pending_fw_ota.load(Ordering::Relaxed)
                        || sh.pending_power_mode.lock_ok().is_some()
                    {
                        break;
                    }
                    let rem = interval_dur.saturating_sub(tick_start.elapsed());
                    thread::sleep(rem.min(Duration::from_millis(40)));
                }
            }

            cpu_temp.close();
        });
    }

    if open_ui_on_start {
        shared.open_settings_window();
    }

    Some(shared)
}

fn drain_rx_during_ota(
    s: &mut TcpStream,
    sh: &Arc<DaemonShared>,
    rx_buf: &mut Vec<u8>,
    media: &MediaWatcher,
    audio: &AudioController,
    weather: &WeatherWatcher,
    cpu_temp: &PawnIOCpuTempReader,
) {
    let mut tmp = [0u8; 1024];
    let _ = s.set_nonblocking(true);
    loop {
        match s.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                rx_buf.extend_from_slice(&tmp[..n]);
                while let Some(pos) = rx_buf.iter().position(|&b| b == b'\n') {
                    let raw_line: Vec<u8> = rx_buf.drain(..=pos).collect();
                    let txt = String::from_utf8_lossy(&raw_line);
                    if let Ok(cmd) = serde_json::from_str::<serde_json::Value>(txt.trim()) {
                        handle_board_cmd(&cmd, sh, media, audio, weather, cpu_temp);
                    }
                }
            }
            Err(_) => break,
        }
    }
}

fn stream_firmware_ota(
    s: &mut TcpStream,
    token: &str,
    sh: &Arc<DaemonShared>,
    rx_buf: &mut Vec<u8>,
    media: &MediaWatcher,
    audio: &AudioController,
    weather: &WeatherWatcher,
    cpu_temp: &PawnIOCpuTempReader,
) -> bool {
    if token.trim().is_empty() {
        *sh.fw_ota.lock_ok() = FwOtaStatus {
            state: "error".into(),
            pct: 0,
            message: "Imposta il codice di sicurezza (Sistema) per aggiornare il firmware".into(),
        };
        return true;
    }
    let Some(fw_path) = find_bundled_firmware() else {
        *sh.fw_ota.lock_ok() = FwOtaStatus {
            state: "error".into(),
            pct: 0,
            message: "Binario ARM non trovato".into(),
        };
        return true;
    };
    let Ok(bytes) = std::fs::read(&fw_path) else {
        *sh.fw_ota.lock_ok() = FwOtaStatus {
            state: "error".into(),
            pct: 0,
            message: "Impossibile leggere il firmware".into(),
        };
        return true;
    };
    if bytes.is_empty() {
        return true;
    }

    let hash = sha256_hex(&bytes);
    let _ = s.set_write_timeout(Some(Duration::from_secs(5)));
    let _ = s.set_nonblocking(false);

    let mut begin = json!({
        "cmd": "fw_begin",
        "token": token,
        "size": bytes.len(),
        "sha256": hash,
        "ver": env!("CARGO_PKG_VERSION"),
    })
    .to_string();
    begin.push('\n');
    if s.write_all(begin.as_bytes()).is_err() {
        *sh.fw_ota.lock_ok() = FwOtaStatus {
            state: "error".into(),
            pct: 0,
            message: "Connessione interrotta all'avvio OTA".into(),
        };
        return false;
    }

    const CHUNK_RAW: usize = 12 * 1024;
    let total = bytes.len();
    let mut sent = 0usize;
    for (seq, chunk) in bytes.chunks(CHUNK_RAW).enumerate() {
        let b64 = base64::engine::general_purpose::STANDARD.encode(chunk);
        let mut line = json!({
            "cmd": "fw_chunk",
            "token": token,
            "seq": seq,
            "b64": b64,
        })
        .to_string();
        line.push('\n');

        let _ = s.set_nonblocking(false);
        if s.write_all(line.as_bytes()).is_err() {
            *sh.fw_ota.lock_ok() = FwOtaStatus {
                state: "error".into(),
                pct: ((sent * 100) / total) as u8,
                message: "Errore invio pacchetto firmware".into(),
            };
            return false;
        }
        sent += chunk.len();
        let pct = ((sent * 100) / total).min(99) as u8;
        *sh.fw_ota.lock_ok() = FwOtaStatus {
            state: "sending".into(),
            pct,
            message: format!("Invio in corso ({}%)...", pct),
        };
        drain_rx_during_ota(s, sh, rx_buf, media, audio, weather, cpu_temp);
        if sh.fw_ota.lock_ok().state == "error" {
            let _ = s.set_nonblocking(true);
            return true;
        }
        thread::sleep(Duration::from_millis(6));
    }

    *sh.fw_ota.lock_ok() = FwOtaStatus {
        state: "verifying".into(),
        pct: 100,
        message: "Verifica SHA-256 e riavvio pannello...".into(),
    };

    let mut commit = json!({
        "cmd": "fw_commit",
        "token": token,
    })
    .to_string();
    commit.push('\n');
    let _ = s.set_nonblocking(false);
    if s.write_all(commit.as_bytes()).is_err() {
        return false;
    }
    for _ in 0..30 {
        thread::sleep(Duration::from_millis(100));
        drain_rx_during_ota(s, sh, rx_buf, media, audio, weather, cpu_temp);
        let st = sh.fw_ota.lock_ok().state.clone();
        if st == "done" || st == "error" {
            break;
        }
    }
    let _ = s.set_nonblocking(true);
    true
}

fn handle_board_cmd(
    cmd: &serde_json::Value,
    sh: &Arc<DaemonShared>,
    media: &MediaWatcher,
    audio: &AudioController,
    weather: &WeatherWatcher,
    cpu_temp: &PawnIOCpuTempReader,
) {
    let expected_tok = sh.cfg.lock_ok().lan_token.clone();
    if !expected_tok.is_empty() {
        let rx_tok = cmd.get("token").and_then(|v| v.as_str()).unwrap_or("");
        if rx_tok != expected_tok {
            return;
        }
    }
    let ctype = cmd.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
    match ctype {
        "media" => {
            if let Some(act) = cmd.get("action").and_then(|v| v.as_str()) {
                if act == "seek" {
                    if let Some(pos_s) = cmd.get("pos_s").and_then(|v| v.as_i64()) {
                        media.send_seek(pos_s);
                    }
                } else {
                    media.send_action(act);
                }
            }
        }
        "detail_open" => {
            let kind = match cmd.get("kind").and_then(|v| v.as_str()).unwrap_or("cpu") {
                "gpu" => DetailMode::Gpu,
                _ => DetailMode::Cpu,
            };
            *sh.detail_req.lock_ok() = Some((kind, Instant::now()));
        }
        "detail_close" => {
            *sh.detail_req.lock_ok() = None;
        }
        "board_diag" => {
            let mut d = BoardDiag::default();
            d.valid = true;
            d.fw = cmd.get("fw").and_then(|v| v.as_str()).unwrap_or("").to_string();
            d.os = cmd.get("os").and_then(|v| v.as_str()).unwrap_or("").to_string();
            d.cpu_pct = cmd.get("cpu_pct").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            d.soc_temp = cmd.get("soc_temp").and_then(|v| v.as_f64()).unwrap_or(-1.0) as f32;
            d.ram_used_mb = cmd.get("ram_used_mb").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            d.ram_total_mb = cmd.get("ram_total_mb").and_then(|v| v.as_i64()).unwrap_or(385) as i32;
            d.uptime_s = cmd.get("uptime_s").and_then(|v| v.as_u64()).unwrap_or(0);
            d.ip = cmd.get("ip").and_then(|v| v.as_str()).unwrap_or("").to_string();
            d.iface = cmd.get("iface").and_then(|v| v.as_str()).unwrap_or("").to_string();
            d.wifi_dbm = cmd.get("wifi_dbm").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            // Dopo l'OTA il pannello si riavvia subito: la conferma "done" puo' perdersi con la
            // connessione. Se la board, ricollegata, riporta la versione dell'app, l'installazione
            // e' riuscita (il binario viene sostituito solo dopo la verifica SHA-256).
            {
                let mut ota = sh.fw_ota.lock_ok();
                if ota.state == "verifying" && !d.fw.is_empty() && d.fw == env!("CARGO_PKG_VERSION") {
                    *ota = FwOtaStatus {
                        state: "done".into(),
                        pct: 100,
                        message: "Firmware installato e verificato con SHA-256".into(),
                    };
                }
            }
            *sh.board_diag.lock_ok() = d;
        }
        "fw_status" => {
            let state = cmd.get("state").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let pct = cmd.get("pct").and_then(|v| v.as_u64()).unwrap_or(0).min(100) as u8;
            let msg = cmd.get("msg").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if !state.is_empty() {
                *sh.fw_ota.lock_ok() = FwOtaStatus { state, pct, message: msg };
            }
        }
        "audio" => {
            let tid = cmd.get("target").and_then(|v| v.as_str()).unwrap_or("master");
            if cmd.get("toggle_mute").and_then(|v| v.as_bool()) == Some(true) {
                audio.toggle_mute(tid);
            } else if let Some(v) = cmd.get("vol").and_then(|v| v.as_i64()) {
                audio.set_volume(tid, v as i32);
            }
        }
        "shortcut" => {
            if let Some(id) = cmd.get("id").and_then(|v| v.as_str()) {
                let snap = sh.cfg.lock_ok().clone();
                execute_shortcut(id, &snap, audio, media);
            }
        }
        "open_web_config" => {
            // Il pulsante "App PC" sulla board apre direttamente la finestra nativa delle Impostazioni!
            sh.open_settings_window();
        }
        "set_city" => {
            if let Some(c) = cmd.get("city").and_then(|v| v.as_str()) {
                let c = c.trim();
                if !c.is_empty() {
                    let loc = {
                        let mut g = sh.cfg.lock_ok();
                        g.set_city_name_only(c);
                        save_config(&g);
                        g.weather_location()
                    };
                    weather.set_location(loc);
                }
            }
        }
        "set_agent" => {
            let mut new_ct = None;
            {
                let mut g = sh.cfg.lock_ok();
                if let Some(intv) = cmd.get("interval").and_then(|v| v.as_f64()) {
                    g.interval = intv.clamp(0.2, 5.0);
                }
                if let Some(ct) = cmd.get("cpu_temp").and_then(|v| v.as_bool()) {
                    g.cpu_temp = ct;
                    new_ct = Some(ct);
                }
                save_config(&g);
            }
            if let Some(ct) = new_ct {
                cpu_temp.set_enabled(ct);
            }
        }
        "board_state" => {
            // Aggiorna la copia locale dello stato della board (se non stiamo per sovrascriverla da PC)
            if !sh.pending_board_push.load(Ordering::Relaxed) {
                let mut new_ct = None;
                {
                    let mut g = sh.cfg.lock_ok();
                    if let Some(v) = cmd.get("theme").and_then(|v| v.as_i64()) { g.board.theme = v as i32; }
                    if let Some(v) = cmd.get("accent").and_then(|v| v.as_i64()) { g.board.accent = v as i32; }
                    if let Some(v) = cmd.get("lang").and_then(|v| v.as_i64()) { g.board.lang = v as i32; }
                    if let Some(v) = cmd.get("brightness").and_then(|v| v.as_i64()) { g.board.brightness = v as i32; }
                    if let Some(v) = cmd.get("auto_ambient").and_then(|v| v.as_i64()) { g.board.auto_ambient = v as i32; }
                    if let Some(v) = cmd.get("warn_temp_c").and_then(|v| v.as_i64()) { g.board.warn_temp_c = v as i32; }
                    if let Some(v) = cmd.get("interval_idx").and_then(|v| v.as_i64()) { g.board.interval_idx = v as i32; }
                    if let Some(v) = cmd.get("flip_180").and_then(|v| v.as_bool()) { g.board.flip_180 = v; }
                    if let Some(v) = cmd.get("user1_mic").and_then(|v| v.as_bool()) { g.board.user1_mic = v; }
                    if let Some(v) = cmd.get("night_enabled").and_then(|v| v.as_bool()) { g.board.night_enabled = v; }
                    if let Some(v) = cmd.get("night_start_min").and_then(|v| v.as_i64()) { g.board.night_start_min = v as i32; }
                    if let Some(v) = cmd.get("night_end_min").and_then(|v| v.as_i64()) { g.board.night_end_min = v as i32; }
                    if let Some(v) = cmd.get("night_brightness").and_then(|v| v.as_i64()) { g.board.night_brightness = v as i32; }
                    if let Some(v) = cmd.get("gaming_auto_open").and_then(|v| v.as_bool()) { g.board.gaming_auto_open = v; }
                    if let Some(v) = cmd.get("gaming_full_bright").and_then(|v| v.as_bool()) { g.board.gaming_full_bright = v; }
                    if let Some(v) = cmd.get("gaming_fps_window").and_then(|v| v.as_i64()) { g.board.gaming_fps_window = v as i32; }
                    g.normalize();
                    if let Some(intv) = cmd.get("interval").and_then(|v| v.as_f64()) {
                        g.interval = intv.clamp(0.2, 5.0);
                    }
                    if let Some(ct) = cmd.get("cpu_temp").and_then(|v| v.as_bool()) {
                        if g.cpu_temp != ct {
                            g.cpu_temp = ct;
                            new_ct = Some(ct);
                        }
                    }
                    save_config(&g);
                }
                if let Some(ct) = new_ct {
                    cpu_temp.set_enabled(ct);
                }
            }
        }
        _ => {}
    }
}
