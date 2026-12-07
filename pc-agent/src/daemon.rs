use crate::audio::AudioController;
use crate::board_setup::{
    parse_ssh_status, parse_wifi_scan_result, parse_wifi_status, should_auto_open_wizard,
    validate_ssh_password_tr, validate_wifi_psk_tr, validate_wifi_ssid_tr, SshSetupStatus,
    WifiScanState, WifiSetupStatus,
};
use crate::i18n::{resolve_app_lang, tr, TextKey};
use crate::updater::{
    check_latest_release, download_and_launch_installer, is_newer_version, open_url_in_browser,
    AppUpdateStatus,
};
use crate::supervise::{spawn_supervised, LockExt};
use crate::collectors::{
    discover_boards_on_lan, execute_shortcut, DetailMode, PawnIOCpuTempReader, PingWatcher, Sampler,
};
use crate::config::{
    is_autostart_enabled, load_config, save_config, set_autostart_enabled, AgentConfig,
    BoardDiag, BoardSettings, DaemonSnapshot, DiscoveredBoard, FwOtaStatus, LivePreview,
    MultiPcStatus, DEFAULT_BOARD_PORT, IPC_PORT,
};
use crate::fw_ota::{find_bundled_firmware, sha256_hex};
use crate::media::MediaWatcher;
use crate::weather::{search_cities_open_meteo, WeatherWatcher};

use base64::Engine;
use serde_json::json;
use std::collections::VecDeque;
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
    pub wifi_scan: Mutex<WifiScanState>,
    pub wifi_setup: Mutex<WifiSetupStatus>,
    pub ssh_setup: Mutex<SshSetupStatus>,
    pub pending_setup_cmds: Mutex<VecDeque<String>>,
    pub wizard_dismissed_session: AtomicBool,
    pub wizard_opened_session: AtomicBool,
    pub detail_req: Mutex<Option<(DetailMode, Instant)>>,
    pub pending_board_push: AtomicBool,
    pub pending_fw_ota: AtomicBool,
    pub pending_prev_token: Mutex<Option<String>>,
    pub pending_power_mode: Mutex<Option<String>>,
    pub force_reconnect: AtomicBool,
    pub stop_flag: AtomicBool,
    pub ui_child: Mutex<Option<Child>>,
    pub app_update: Mutex<AppUpdateStatus>,
    pub manual_update_check: AtomicBool,
    pub auto_ota_attempted_session: AtomicBool,
    pub standby: AtomicBool,
    pub standby_wake: AtomicBool,
    pub rejected_backoff: AtomicBool,
    pub multi_pc: Mutex<MultiPcStatus>,
    pub pending_primary_pc: Mutex<Option<String>>,
}

impl DaemonShared {
    pub fn new(initial: AgentConfig) -> Arc<Self> {
        let tgt = initial.board_target.clone();
        let own_host = sysinfo::System::host_name().unwrap_or_else(|| "DESKTOP".into());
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
            wifi_scan: Mutex::new(WifiScanState {
                scanning: false,
                state: "idle".into(),
                message: String::new(),
                nets: Vec::new(),
            }),
            wifi_setup: Mutex::new(WifiSetupStatus {
                state: "idle".into(),
                ..Default::default()
            }),
            ssh_setup: Mutex::new(SshSetupStatus {
                state: "idle".into(),
                enabled: None,
                message: String::new(),
            }),
            pending_setup_cmds: Mutex::new(VecDeque::new()),
            wizard_dismissed_session: AtomicBool::new(false),
            wizard_opened_session: AtomicBool::new(false),
            detail_req: Mutex::new(None),
            pending_board_push: AtomicBool::new(false),
            pending_fw_ota: AtomicBool::new(false),
            pending_prev_token: Mutex::new(None),
            pending_power_mode: Mutex::new(None),
            force_reconnect: AtomicBool::new(false),
            stop_flag: AtomicBool::new(false),
            ui_child: Mutex::new(None),
            app_update: Mutex::new(AppUpdateStatus {
                state: "idle".into(),
                ..Default::default()
            }),
            manual_update_check: AtomicBool::new(false),
            auto_ota_attempted_session: AtomicBool::new(false),
            standby: AtomicBool::new(false),
            standby_wake: AtomicBool::new(false),
            rejected_backoff: AtomicBool::new(false),
            multi_pc: Mutex::new(MultiPcStatus {
                own_host,
                ..Default::default()
            }),
            pending_primary_pc: Mutex::new(None),
        })
    }

    pub fn request_power_mode(&self, mode: &str) {
        *self.pending_power_mode.lock_ok() = Some(mode.to_string());
    }

    pub fn open_settings_window(&self) {
        self.open_ui_window(false, None);
    }

    pub fn open_settings_on_page(&self, page: usize) {
        self.open_ui_window(false, Some(page));
    }

    pub fn open_wizard_window(&self) {
        self.open_ui_window(true, None);
    }

    fn open_ui_window(&self, start_wizard: bool, page: Option<usize>) {
        let mut guard = self.ui_child.lock_ok();
        if let Some(ref mut child) = *guard {
            if let Ok(None) = child.try_wait() {
                // La finestra Impostazioni e' gia' aperta
                return;
            }
        }
        if let Ok(exe) = env::current_exe() {
            let mut cmd = Command::new(exe);
            cmd.arg("--settings");
            if start_wizard {
                cmd.arg("--wizard");
            }
            if let Some(p) = page {
                cmd.arg("--page").arg(p.to_string());
            }
            if let Ok(child) = cmd.spawn() {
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
        "gaming_summary": b.gaming_summary,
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
                            let connected = sh2.connected.load(Ordering::Relaxed);
                            let active_target = sh2.active_target.lock_ok().clone();
                            let discovered = sh2.discovered.lock_ok().clone();
                            let board_diag = sh2.board_diag.lock_ok().clone();
                            let offer_setup_wizard = !sh2
                                .wizard_dismissed_session
                                .load(Ordering::Relaxed)
                                && should_auto_open_wizard(
                                    connected,
                                    &active_target,
                                    &discovered,
                                    &board_diag,
                                );
                            let snap = DaemonSnapshot {
                                connected,
                                active_target,
                                autostart: is_autostart_enabled(),
                                cfg: sh2.cfg.lock_ok().clone(),
                                discovered,
                                preview: sh2.preview.lock_ok().clone(),
                                board_diag,
                                bundled_fw_available: find_bundled_firmware().is_some(),
                                bundled_fw_version: env!("CARGO_PKG_VERSION").to_string(),
                                fw_ota: sh2.fw_ota.lock_ok().clone(),
                                wifi_scan: sh2.wifi_scan.lock_ok().clone(),
                                wifi_setup: sh2.wifi_setup.lock_ok().clone(),
                                ssh_setup: sh2.ssh_setup.lock_ok().clone(),
                                offer_setup_wizard,
                                app_update: sh2.app_update.lock_ok().clone(),
                                multi_pc: sh2.multi_pc.lock_ok().clone(),
                            };
                            json!({"ok": true, "snapshot": snap})
                        }
                        "check_updates_now" => {
                            {
                                let mut upd = sh2.app_update.lock_ok();
                                upd.state = "checking".into();
                                upd.error_code.clear();
                            }
                            sh2.manual_update_check.store(true, Ordering::Relaxed);
                            json!({"ok": true})
                        }
                        "install_update" => {
                            let st_snap = sh2.app_update.lock_ok().clone();
                            if !st_snap.can_auto_install {
                                json!({"ok": false, "err": "digest_missing"})
                            } else {
                                {
                                    let mut upd = sh2.app_update.lock_ok();
                                    upd.state = "downloading".into();
                                    upd.error_code.clear();
                                }
                                let sh_upd = Arc::clone(&sh2);
                                thread::spawn(move || {
                                    match download_and_launch_installer(&st_snap) {
                                        Ok(()) => {
                                            let mut upd = sh_upd.app_update.lock_ok();
                                            upd.state = "installing".into();
                                            upd.error_code.clear();
                                        }
                                        Err(code) => {
                                            let mut upd = sh_upd.app_update.lock_ok();
                                            upd.state = "error".into();
                                            upd.error_code = code.to_string();
                                            if code == "digest_mismatch" || code == "digest_missing" {
                                                upd.can_auto_install = false;
                                            }
                                        }
                                    }
                                });
                                json!({"ok": true})
                            }
                        }
                        "open_release_page" => {
                            let url = sh2.app_update.lock_ok().html_url.clone();
                            open_url_in_browser(&url);
                            json!({"ok": true})
                        }
                        "wifi_scan" => {
                            let lang = resolve_app_lang(sh2.cfg.lock_ok().app_lang);
                            if !sh2.connected.load(Ordering::Relaxed) {
                                *sh2.wifi_scan.lock_ok() = WifiScanState {
                                    scanning: false,
                                    state: "error".into(),
                                    message: tr(lang, TextKey::DaemonNotConnected).into(),
                                    nets: Vec::new(),
                                };
                                json!({"ok": false, "err": "not_connected"})
                            } else {
                                let prev_nets = sh2.wifi_scan.lock_ok().nets.clone();
                                *sh2.wifi_scan.lock_ok() = WifiScanState {
                                    scanning: true,
                                    state: "scanning".into(),
                                    message: tr(lang, TextKey::DaemonScanningWifi).into(),
                                    nets: prev_nets,
                                };
                                let tok = sh2.cfg.lock_ok().lan_token.clone();
                                let cmd_line = json!({
                                    "cmd": "wifi_scan",
                                    "token": tok,
                                })
                                .to_string();
                                sh2.pending_setup_cmds.lock_ok().push_back(cmd_line);
                                json!({"ok": true})
                            }
                        }
                        "set_wifi" => {
                            let lang = resolve_app_lang(sh2.cfg.lock_ok().app_lang);
                            let ssid = req.get("ssid").and_then(|v| v.as_str()).unwrap_or("");
                            let psk = req.get("psk").and_then(|v| v.as_str()).unwrap_or("");
                            if let Err(msg) =
                                validate_wifi_ssid_tr(lang, ssid).and_then(|_| validate_wifi_psk_tr(lang, psk))
                            {
                                *sh2.wifi_setup.lock_ok() = WifiSetupStatus {
                                    state: "error".into(),
                                    ssid: ssid.to_string(),
                                    ip: String::new(),
                                    reason: "validation".into(),
                                    message: msg.to_string(),
                                };
                                json!({"ok": false, "err": msg})
                            } else if !sh2.connected.load(Ordering::Relaxed) {
                                *sh2.wifi_setup.lock_ok() = WifiSetupStatus {
                                    state: "error".into(),
                                    ssid: ssid.to_string(),
                                    ip: String::new(),
                                    reason: "not_connected".into(),
                                    message: tr(lang, TextKey::DaemonNotConnected).into(),
                                };
                                json!({"ok": false, "err": "not_connected"})
                            } else {
                                *sh2.wifi_setup.lock_ok() = WifiSetupStatus {
                                    state: "connecting".into(),
                                    ssid: ssid.to_string(),
                                    ip: String::new(),
                                    reason: String::new(),
                                    message: tr(lang, TextKey::DaemonSendingWifi).into(),
                                };
                                let tok = sh2.cfg.lock_ok().lan_token.clone();
                                let cmd_line = json!({
                                    "cmd": "set_wifi",
                                    "token": tok,
                                    "ssid": ssid,
                                    "psk": psk,
                                })
                                .to_string();
                                sh2.pending_setup_cmds.lock_ok().push_back(cmd_line);
                                json!({"ok": true})
                            }
                        }
                        "set_ssh" => {
                            let lang = resolve_app_lang(sh2.cfg.lock_ok().app_lang);
                            let enabled = req.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
                            let pw = req.get("password").and_then(|v| v.as_str()).unwrap_or("");
                            let valid_res = if enabled {
                                validate_ssh_password_tr(lang, pw)
                            } else {
                                Ok(())
                            };
                            if let Err(msg) = valid_res {
                                *sh2.ssh_setup.lock_ok() = SshSetupStatus {
                                    state: "error".into(),
                                    enabled: None,
                                    message: msg.to_string(),
                                };
                                json!({"ok": false, "err": msg})
                            } else if !sh2.connected.load(Ordering::Relaxed) {
                                *sh2.ssh_setup.lock_ok() = SshSetupStatus {
                                    state: "error".into(),
                                    enabled: None,
                                    message: tr(lang, TextKey::DaemonNotConnected).into(),
                                };
                                json!({"ok": false, "err": "not_connected"})
                            } else {
                                *sh2.ssh_setup.lock_ok() = SshSetupStatus {
                                    state: "sending".into(),
                                    enabled: None,
                                    message: tr(lang, TextKey::DaemonApplyingSsh).into(),
                                };
                                let tok = sh2.cfg.lock_ok().lan_token.clone();
                                let mut obj = json!({
                                    "cmd": "set_ssh",
                                    "token": tok,
                                    "enabled": enabled,
                                });
                                if enabled {
                                    obj["password"] = json!(pw);
                                }
                                sh2.pending_setup_cmds.lock_ok().push_back(obj.to_string());
                                json!({"ok": true})
                            }
                        }
                        "dismiss_wizard" => {
                            sh2.wizard_dismissed_session.store(true, Ordering::Relaxed);
                            json!({"ok": true})
                        }
                        "install_firmware" => {
                            let lang = resolve_app_lang(sh2.cfg.lock_ok().app_lang);
                            if !sh2.connected.load(Ordering::Relaxed) {
                                *sh2.fw_ota.lock_ok() = FwOtaStatus {
                                    state: "error".into(),
                                    pct: 0,
                                    message: tr(lang, TextKey::DaemonNotConnected).into(),
                                };
                                json!({"ok": false, "err": "not_connected"})
                            } else if find_bundled_firmware().is_none() {
                                *sh2.fw_ota.lock_ok() = FwOtaStatus {
                                    state: "error".into(),
                                    pct: 0,
                                    message: tr(lang, TextKey::DaemonArmMissing).into(),
                                };
                                json!({"ok": false, "err": "no_firmware"})
                            } else {
                                *sh2.fw_ota.lock_ok() = FwOtaStatus {
                                    state: "sending".into(),
                                    pct: 0,
                                    message: tr(lang, TextKey::DaemonPreparingOta).into(),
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
                        "set_primary_pc" => {
                            let host = req.get("host").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            *sh2.pending_primary_pc.lock_ok() = Some(host);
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
                let is_standby = sh.standby.load(Ordering::Relaxed);
                let pkt = sampler.sample(
                    &cfg_snap,
                    &media,
                    &weather,
                    &audio,
                    &cpu_temp,
                    &ping,
                    detail_mode,
                    is_standby,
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

                    // Eventuale cambio PC principale (Lotto K)
                    if io_ok {
                        let pri_pc = sh.pending_primary_pc.lock_ok().take();
                        if let Some(host) = pri_pc {
                            let tok = sh.cfg.lock_ok().lan_token.clone();
                            let mut cmd_line = json!({
                                "cmd": "set_board_cfg",
                                "token": tok,
                                "primary_pc": host,
                            })
                            .to_string();
                            cmd_line.push('\n');
                            let _ = s.set_nonblocking(false);
                            if s.write_all(cmd_line.as_bytes()).is_err() {
                                io_ok = false;
                                *sh.pending_primary_pc.lock_ok() = Some(host);
                            }
                            let _ = s.set_nonblocking(true);
                        }
                    }

                    // Eventuali comandi di prima configurazione (wifi_scan, set_wifi, set_ssh)
                    if io_ok {
                        loop {
                            let next_setup = sh.pending_setup_cmds.lock_ok().pop_front();
                            let Some(mut cmd_line) = next_setup else { break };
                            cmd_line.push('\n');
                            let _ = s.set_nonblocking(false);
                            if s.write_all(cmd_line.as_bytes()).is_err() {
                                io_ok = false;
                                break;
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
                            let sent_gsum_id = pkt.gaming_summary.as_ref().map(|g| g.id);
                            let sent_notify_id = pkt.notify.as_ref().map(|n| n.id);
                            json_line.push('\n');
                            let _ = s.set_nonblocking(false);
                            if s.write_all(json_line.as_bytes()).is_ok() {
                                if sent_art_id > 0 {
                                    media.ack_art_sent(sent_art_id);
                                }
                                if let Some(gid) = sent_gsum_id {
                                    sampler.ack_gaming_summary_sent(gid);
                                }
                                if let Some(nid) = sent_notify_id {
                                    sampler.ack_notify_sent(nid);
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
                        sh.standby.store(false, Ordering::Relaxed);
                        sh.wizard_dismissed_session.store(false, Ordering::Relaxed);
                        sh.wizard_opened_session.store(false, Ordering::Relaxed);
                        *sh.detail_req.lock_ok() = None;
                        *sh.board_diag.lock_ok() = BoardDiag::default();
                        let was_rejected = sh.rejected_backoff.swap(false, Ordering::Relaxed);
                        {
                            let mut mp = sh.multi_pc.lock_ok();
                            let kept_host = mp.own_host.clone();
                            let kept_rej = if was_rejected {
                                mp.rejected_msg.clone()
                            } else {
                                String::new()
                            };
                            *mp = MultiPcStatus {
                                own_host: kept_host,
                                rejected_msg: kept_rej,
                                ..Default::default()
                            };
                        }
                        rx_buf.clear();
                        next_conn_try = Instant::now() + Duration::from_secs(if was_rejected { 5 } else { 1 });
                    }
                }

                let interval_dur = if sh.standby.load(Ordering::Relaxed) {
                    Duration::from_secs(2)
                } else {
                    Duration::from_secs_f64(sh.cfg.lock_ok().interval.clamp(0.2, 5.0))
                };
                while tick_start.elapsed() < interval_dur {
                    if sh.stop_flag.load(Ordering::Relaxed)
                        || sh.force_reconnect.load(Ordering::Relaxed)
                        || sh.standby_wake.swap(false, Ordering::Relaxed)
                        || sh.pending_board_push.load(Ordering::Relaxed)
                        || sh.pending_fw_ota.load(Ordering::Relaxed)
                        || sh.pending_power_mode.lock_ok().is_some()
                        || sh.pending_primary_pc.lock_ok().is_some()
                        || !sh.pending_setup_cmds.lock_ok().is_empty()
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

    // 3. Thread supervisionato di controllo aggiornamenti app da GitHub (60 s dopo avvio + ogni 24 h)
    {
        let sh = Arc::clone(&shared);
        spawn_supervised("updater", move || {
            let boot_wait = Instant::now();
            while !sh.stop_flag.load(Ordering::Relaxed)
                && !sh.manual_update_check.load(Ordering::Relaxed)
                && boot_wait.elapsed() < Duration::from_secs(60)
            {
                thread::sleep(Duration::from_millis(500));
            }

            let mut last_auto_check: Option<Instant> = None;
            while !sh.stop_flag.load(Ordering::Relaxed) {
                let manual = sh.manual_update_check.swap(false, Ordering::Relaxed);
                let auto_on = sh.cfg.lock_ok().auto_check_updates;
                let auto_due = auto_on
                    && match last_auto_check {
                        None => true,
                        Some(t) => t.elapsed() >= Duration::from_secs(24 * 3600),
                    };

                if manual || auto_due {
                    {
                        let mut upd = sh.app_update.lock_ok();
                        upd.state = "checking".into();
                        upd.error_code.clear();
                    }
                    let res = check_latest_release(env!("CARGO_PKG_VERSION"));
                    let busy_downloading = {
                        let st = sh.app_update.lock_ok().state.clone();
                        st == "downloading" || st == "installing"
                    };
                    if !busy_downloading {
                        *sh.app_update.lock_ok() = res;
                    }
                    last_auto_check = Some(Instant::now());
                }

                thread::sleep(Duration::from_millis(500));
            }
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
    let lang = resolve_app_lang(sh.cfg.lock_ok().app_lang);
    if token.trim().is_empty() {
        *sh.fw_ota.lock_ok() = FwOtaStatus {
            state: "error".into(),
            pct: 0,
            message: tr(lang, TextKey::DaemonNeedTokenOta).into(),
        };
        return true;
    }
    let Some(fw_path) = find_bundled_firmware() else {
        *sh.fw_ota.lock_ok() = FwOtaStatus {
            state: "error".into(),
            pct: 0,
            message: tr(lang, TextKey::DaemonArmMissing).into(),
        };
        return true;
    };
    let Ok(bytes) = std::fs::read(&fw_path) else {
        *sh.fw_ota.lock_ok() = FwOtaStatus {
            state: "error".into(),
            pct: 0,
            message: tr(lang, TextKey::DaemonReadFwErr).into(),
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
            message: tr(lang, TextKey::DaemonStartOtaErr).into(),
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
                message: tr(lang, TextKey::DaemonSendChunkErr).into(),
            };
            return false;
        }
        sent += chunk.len();
        let pct = ((sent * 100) / total).min(99) as u8;
        *sh.fw_ota.lock_ok() = FwOtaStatus {
            state: "sending".into(),
            pct,
            message: format!("{} ({}%)...", tr(lang, TextKey::DaemonSendingPctFmt), pct),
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
        message: tr(lang, TextKey::DaemonVerifyingOta).into(),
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
    let ctype = cmd.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
    let is_status_reply = matches!(
        ctype,
        "wifi_scan_result" | "wifi_status" | "ssh_status" | "fw_status" | "error"
    );
    let expected_tok = sh.cfg.lock_ok().lan_token.clone();
    if !expected_tok.is_empty() && !is_status_reply {
        let rx_tok = cmd.get("token").and_then(|v| v.as_str()).unwrap_or("");
        if rx_tok != expected_tok {
            return;
        }
    }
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
            sh.multi_pc.lock_ok().rejected_msg.clear();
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
            d.wifi_ip = cmd.get("wifi_ip").and_then(|v| v.as_str()).unwrap_or("").to_string();
            d.ssh_enabled = cmd.get("ssh_enabled").and_then(|v| v.as_bool()).unwrap_or(false);
            // Dopo l'OTA il pannello si riavvia subito: la conferma "done" puo' perdersi con la
            // connessione. Se la board, ricollegata, riporta la versione dell'app, l'installazione
            // e' riuscita (il binario viene sostituito solo dopo la verifica SHA-256).
            let lang = resolve_app_lang(sh.cfg.lock_ok().app_lang);
            {
                let mut ota = sh.fw_ota.lock_ok();
                if ota.state == "verifying" && !d.fw.is_empty() && d.fw == env!("CARGO_PKG_VERSION") {
                    *ota = FwOtaStatus {
                        state: "done".into(),
                        pct: 100,
                        message: tr(lang, TextKey::DaemonDoneOta).into(),
                    };
                }
            }
            let auto_ota = {
                let g = sh.cfg.lock_ok();
                g.auto_update_board
                    && !g.lan_token.trim().is_empty()
                    && find_bundled_firmware().is_some()
                    && !d.fw.is_empty()
                    && is_newer_version(env!("CARGO_PKG_VERSION"), &d.fw)
                    && !sh.preview.lock_ok().gaming.active
                    && sh.fw_ota.lock_ok().state == "idle"
            };
            if auto_ota && !sh.auto_ota_attempted_session.swap(true, Ordering::Relaxed) {
                *sh.fw_ota.lock_ok() = FwOtaStatus {
                    state: "sending".into(),
                    pct: 0,
                    message: tr(lang, TextKey::DaemonPreparingOta).into(),
                };
                sh.pending_fw_ota.store(true, Ordering::Relaxed);
            }
            let auto_wiz = !sh.wizard_dismissed_session.load(Ordering::Relaxed)
                && should_auto_open_wizard(
                    sh.connected.load(Ordering::Relaxed),
                    &sh.active_target.lock_ok(),
                    &sh.discovered.lock_ok(),
                    &d,
                );
            *sh.board_diag.lock_ok() = d;
            if auto_wiz && !sh.wizard_opened_session.swap(true, Ordering::Relaxed) {
                sh.open_wizard_window();
            }
        }
        "wifi_scan_result" => {
            if let Some(scan) = parse_wifi_scan_result(cmd) {
                *sh.wifi_scan.lock_ok() = scan;
            }
        }
        "wifi_status" => {
            if let Some(ws) = parse_wifi_status(cmd) {
                if ws.state == "connected" && !ws.ip.is_empty() {
                    sh.board_diag.lock_ok().wifi_ip = ws.ip.clone();
                }
                *sh.wifi_setup.lock_ok() = ws;
            }
        }
        "ssh_status" => {
            if let Some(ss) = parse_ssh_status(cmd) {
                if ss.state == "ok" {
                    if let Some(en) = ss.enabled {
                        sh.board_diag.lock_ok().ssh_enabled = en;
                    }
                }
                *sh.ssh_setup.lock_ok() = ss;
            }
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
        "error" => {
            let code = cmd.get("code").and_then(|v| v.as_str()).unwrap_or("");
            let msg = cmd.get("msg").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if code == "max_agents" {
                let mut mp = sh.multi_pc.lock_ok();
                mp.rejected_msg = msg;
                sh.rejected_backoff.store(true, Ordering::Relaxed);
            }
        }
        "board_state" => {
            let woke_from_standby = {
                let mut mp = sh.multi_pc.lock_ok();
                let own_h = mp.own_host.clone();
                let woke = apply_board_state_multi_pc(cmd, &own_h, &mut mp);
                sh.standby.store(mp.standby, Ordering::Relaxed);
                woke
            };
            if woke_from_standby {
                media.request_art_resend();
                sh.standby_wake.store(true, Ordering::Relaxed);
            }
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
                    if let Some(v) = cmd.get("gaming_summary").and_then(|v| v.as_bool()) { g.board.gaming_summary = v; }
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

pub fn apply_board_state_multi_pc(
    cmd: &serde_json::Value,
    own_host: &str,
    multi: &mut MultiPcStatus,
) -> bool {
    let prev_standby = multi.standby;
    if let Some(sb) = cmd.get("standby").and_then(|v| v.as_bool()) {
        multi.standby = sb;
    }
    if let Some(c) = cmd.get("pc_count").and_then(|v| v.as_u64()) {
        multi.pc_count = c.min(2) as u8;
    }
    if let Some(s) = cmd.get("active_pc").and_then(|v| v.as_str()) {
        multi.active_pc = s.to_string();
    }
    if let Some(s) = cmd.get("primary_pc").and_then(|v| v.as_str()) {
        multi.primary_pc = s.to_string();
    }
    if let Some(s) = cmd.get("other_pc").and_then(|v| v.as_str()) {
        multi.other_pc = s.to_string();
    }
    if let Some(b) = cmd.get("other_pc_active").and_then(|v| v.as_bool()) {
        multi.other_pc_active = b;
    }
    if let Some(b) = cmd.get("other_pc_gaming").and_then(|v| v.as_bool()) {
        multi.other_pc_gaming = b;
    }
    multi.rejected_msg.clear();
    if multi.own_host.is_empty() && !own_host.is_empty() {
        multi.own_host = own_host.to_string();
    }
    prev_standby && !multi.standby
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_state_multi_pc_tracks_standby_and_wake_transition() {
        let mut st = MultiPcStatus {
            own_host: "DESKTOP-PRO".into(),
            rejected_msg: "old error".into(),
            ..Default::default()
        };
        let to_standby = json!({
            "cmd": "board_state",
            "standby": true,
            "pc_count": 2,
            "active_pc": "LAPTOP-WORK",
            "primary_pc": "DESKTOP-PRO",
            "other_pc": "LAPTOP-WORK",
            "other_pc_active": true,
            "other_pc_gaming": true,
        });
        assert!(!apply_board_state_multi_pc(&to_standby, "DESKTOP-PRO", &mut st));
        assert!(st.standby);
        assert_eq!(st.pc_count, 2);
        assert_eq!(st.active_pc, "LAPTOP-WORK");
        assert_eq!(st.other_pc, "LAPTOP-WORK");
        assert!(st.other_pc_active);
        assert!(st.other_pc_gaming);
        assert!(st.rejected_msg.is_empty());

        let to_active = json!({
            "cmd": "board_state",
            "standby": false,
            "pc_count": 2,
            "active_pc": "DESKTOP-PRO",
            "primary_pc": "DESKTOP-PRO",
            "other_pc": "LAPTOP-WORK",
            "other_pc_active": false,
            "other_pc_gaming": false,
        });
        assert!(apply_board_state_multi_pc(&to_active, "DESKTOP-PRO", &mut st));
        assert!(!st.standby);
        assert_eq!(st.active_pc, "DESKTOP-PRO");
        assert!(!st.other_pc_active);
    }
}
