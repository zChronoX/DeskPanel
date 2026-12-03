use crate::audio::{AudioChannel, AudioController};
use crate::config::{AgentConfig, DiscoveredBoard, PAWNIO_PORT};
use crate::media::{MediaMetrics, MediaWatcher};
use crate::nvml::{GpuMetrics, NvmlReader};
use crate::weather::{WeatherMetrics, WeatherWatcher};

use serde::Serialize;
use std::collections::BTreeSet;
use std::env;
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{Disks, Networks, System};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Ioctl::IOCTL_DISK_PERFORMANCE;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

#[link(name = "user32")]
extern "system" {
    fn LockWorkStation() -> i32;
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct WinSystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[repr(C)]
struct WinTimeZoneInformation {
    bias: i32,
    standard_name: [u16; 32],
    standard_date: WinSystemTime,
    standard_bias: i32,
    daylight_name: [u16; 32],
    daylight_date: WinSystemTime,
    daylight_bias: i32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetTimeZoneInformation(lp_time_zone_information: *mut WinTimeZoneInformation) -> u32;
}

/// Restituisce l'offset del fuso orario locale del PC rispetto a UTC in secondi (inclusa ora legale)
fn local_utc_offset_seconds() -> i32 {
    unsafe {
        let mut tzi: WinTimeZoneInformation = std::mem::zeroed();
        let rc = GetTimeZoneInformation(&mut tzi);
        let total_bias_min = match rc {
            1 => tzi.bias + tzi.standard_bias, // TIME_ZONE_ID_STANDARD
            2 => tzi.bias + tzi.daylight_bias, // TIME_ZONE_ID_DAYLIGHT
            _ => tzi.bias,
        };
        -total_bias_min * 60
    }
}

// ------------------------------- Latenza Rete (Ping RTT ogni 3s)
pub struct PingWatcher {
    state: Arc<Mutex<(Option<i32>, bool)>>,
}

impl PingWatcher {
    pub fn new() -> Self {
        let state = Arc::new(Mutex::new((None, false)));
        let st = Arc::clone(&state);
        thread::spawn(move || {
            let targets = [
                SocketAddr::from((Ipv4Addr::new(1, 1, 1, 1), 53)),
                SocketAddr::from((Ipv4Addr::new(8, 8, 8, 8), 53)),
            ];
            loop {
                let mut found_ms = None;
                for addr in &targets {
                    let t0 = Instant::now();
                    if TcpStream::connect_timeout(addr, Duration::from_millis(1100)).is_ok() {
                        found_ms = Some((t0.elapsed().as_secs_f64() * 1000.0).round().max(1.0) as i32);
                        break;
                    }
                }
                {
                    let mut g = st.lock().unwrap();
                    if let Some(ms) = found_ms {
                        g.0 = Some(ms);
                        g.1 = false;
                    } else {
                        g.1 = true;
                    }
                }
                thread::sleep(Duration::from_secs(3));
            }
        });
        Self { state }
    }

    pub fn get(&self) -> (Option<i32>, bool) {
        *self.state.lock().unwrap()
    }
}

// ------------------------------- Temperatura CPU Opzionale (PawnIO + LHM)
struct PawnIOInner {
    enabled: bool,
    stream: Option<TcpStream>,
    last_val: Option<f32>,
    last_poll: Instant,
    launch_attempted: bool,
}

pub struct PawnIOCpuTempReader {
    inner: Mutex<PawnIOInner>,
}

fn find_cpu_helper_exe() -> Option<PathBuf> {
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            let bundled = dir.join("helper").join("cpu_temp_helper.exe");
            if bundled.exists() {
                return Some(bundled);
            }
            let sibling = dir.join("cpu_temp_helper.exe");
            if sibling.exists() {
                return Some(sibling);
            }
            // Percorso di sviluppo nel repository
            if let Some(root) = dir.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
                let dev = root
                    .join("pc-agent")
                    .join("pawnio-helper")
                    .join("bin")
                    .join("Release")
                    .join("net8.0-windows")
                    .join("cpu_temp_helper.exe");
                if dev.exists() {
                    return Some(dev);
                }
            }
        }
    }
    let rel = PathBuf::from("pc-agent/pawnio-helper/bin/Release/net8.0-windows/cpu_temp_helper.exe");
    if rel.exists() {
        return Some(rel);
    }
    None
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl PawnIOCpuTempReader {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(PawnIOInner {
                enabled: false,
                stream: None,
                last_val: None,
                last_poll: Instant::now() - Duration::from_secs(5),
                launch_attempted: false,
            }),
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        let mut g = self.inner.lock().unwrap();
        if g.enabled == enabled {
            return;
        }
        g.enabled = enabled;
        g.launch_attempted = false;
        if !enabled {
            Self::stop_helper(&mut g);
            g.last_val = None;
        }
    }

    pub fn close(&self) {
        let mut g = self.inner.lock().unwrap();
        g.enabled = false;
        Self::stop_helper(&mut g);
    }

    fn stop_helper(g: &mut PawnIOInner) {
        if let Some(mut s) = g.stream.take() {
            let _ = s.write_all(b"quit\n");
            let _ = s.flush();
        } else if let Ok(mut s) = TcpStream::connect_timeout(
            &SocketAddr::from((Ipv4Addr::LOCALHOST, PAWNIO_PORT)),
            Duration::from_millis(250),
        ) {
            let _ = s.write_all(b"quit\n");
        }
    }

    fn ensure_started(g: &mut PawnIOInner) -> bool {
        if g.stream.is_some() {
            return true;
        }
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, PAWNIO_PORT));
        if let Ok(s) = TcpStream::connect_timeout(&addr, Duration::from_millis(250)) {
            let _ = s.set_read_timeout(Some(Duration::from_millis(900)));
            let _ = s.set_write_timeout(Some(Duration::from_millis(900)));
            g.stream = Some(s);
            return true;
        }
        if g.launch_attempted {
            return false;
        }
        let Some(helper_exe) = find_cpu_helper_exe() else {
            return false;
        };
        g.launch_attempted = true;

        // L'avvio (con l'eventuale richiesta UAC) gira in un thread a parte: il thread che manda
        // i dati alla board non resta mai fermo ad aspettare la conferma dell'utente.
        // Le letture successive si collegano da sole appena l'helper e' in ascolto.
        thread::spawn(move || Self::launch_helper(helper_exe));
        false
    }

    fn launch_helper(helper_exe: PathBuf) {
        // L'helper riceve il PID dell'agent e si chiude da solo se l'agent termina,
        // cosi' non resta attivo come amministratore con PawnIO aperto.
        let args = format!("--port {} --parent-pid {}", PAWNIO_PORT, std::process::id());
        let work_dir = helper_exe.parent().unwrap_or(Path::new(".")).to_path_buf();

        let is_admin = unsafe { IsUserAnAdmin().as_bool() };
        if is_admin {
            let _ = Command::new(&helper_exe)
                .args(args.split_whitespace())
                .current_dir(&work_dir)
                .spawn();
            return;
        }
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let exe_w = to_wide(&helper_exe.to_string_lossy());
            let args_w = to_wide(&args);
            let dir_w = to_wide(&work_dir.to_string_lossy());
            let _ = ShellExecuteW(
                None,
                w!("runas"),
                PCWSTR(exe_w.as_ptr()),
                PCWSTR(args_w.as_ptr()),
                PCWSTR(dir_w.as_ptr()),
                SW_HIDE,
            );
        }
    }

    pub fn read(&self) -> Option<f32> {
        let mut g = self.inner.lock().unwrap();
        if !g.enabled {
            return None;
        }
        if g.last_poll.elapsed() < Duration::from_millis(950) && g.last_val.is_some() {
            return g.last_val;
        }
        if !Self::ensure_started(&mut g) {
            return None;
        }
        if let Some(mut s) = g.stream.take() {
            if s.write_all(b"temp\n").is_ok() {
                let mut reader = BufReader::new(s);
                let mut line = String::new();
                if reader.read_line(&mut line).is_ok() {
                    g.last_poll = Instant::now();
                    let trimmed = line.trim();
                    g.last_val = if trimmed.is_empty() || trimmed == "null" {
                        None
                    } else {
                        trimmed.parse::<f32>().ok().map(|v| (v * 10.0).round() / 10.0)
                    };
                    g.stream = Some(reader.into_inner());
                    return g.last_val;
                }
            }
        }
        g.last_val
    }
}

// ------------------------------- Lettura I/O Disco Windows (PhysicalDrive0)
#[repr(C)]
#[derive(Default)]
struct DiskPerformanceWin32 {
    bytes_read: i64,
    bytes_written: i64,
    read_time: i64,
    write_time: i64,
    idle_time: i64,
    read_count: u32,
    write_count: u32,
    queue_depth: u32,
    split_count: u32,
    query_time: i64,
    storage_device_number: u32,
    storage_manager_name: [u16; 8],
}

fn read_disk_io_bytes() -> Option<(u64, u64)> {
    unsafe {
        let h = CreateFileW(
            w!("\\\\.\\PhysicalDrive0"),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            Default::default(),
            None,
        )
        .ok()?;
        let mut perf = DiskPerformanceWin32::default();
        let mut ret: u32 = 0;
        let ok = DeviceIoControl(
            h,
            IOCTL_DISK_PERFORMANCE,
            None,
            0,
            Some(&mut perf as *mut _ as *mut std::ffi::c_void),
            std::mem::size_of::<DiskPerformanceWin32>() as u32,
            Some(&mut ret),
            None,
        )
        .is_ok();
        let _ = CloseHandle(h);
        if ok && perf.bytes_read >= 0 && perf.bytes_written >= 0 {
            Some((perf.bytes_read as u64, perf.bytes_written as u64))
        } else {
            None
        }
    }
}

// ------------------------------- Auto-Discovery LAN / Wi-Fi (UDP Broadcast)

/// Reti IPv4 di tutte le schede di rete attive: (indirizzo locale, indirizzo di broadcast).
/// Serve sui PC con piu' schede (Ethernet + Wi-Fi, VPN, adattatori virtuali): prima il broadcast
/// partiva solo dalla scheda della strada verso internet e poteva non raggiungere la rete della board.
fn local_ipv4_networks() -> Vec<(Ipv4Addr, Ipv4Addr)> {
    let nets = Networks::new_with_refreshed_list();
    let mut out: Vec<(Ipv4Addr, Ipv4Addr)> = Vec::new();
    for (_name, data) in &nets {
        for n in data.ip_networks() {
            let IpAddr::V4(addr) = n.addr else { continue };
            if addr.is_loopback() || addr.is_link_local() || addr.is_unspecified() {
                continue;
            }
            let prefix = u32::from(n.prefix.min(32));
            if prefix == 0 || prefix >= 31 {
                continue; // nessun broadcast su /31, /32 (es. VPN punto-punto)
            }
            let mask: u32 = u32::MAX << (32 - prefix);
            let bcast = Ipv4Addr::from(u32::from(addr) | !mask);
            if !out.iter().any(|(a, _)| *a == addr) {
                out.push((addr, bcast));
            }
        }
    }
    out
}

pub fn discover_boards_on_lan(port: u16, timeout_ms: u64) -> Vec<DiscoveredBoard> {
    const PROBE: &[u8] = b"DESKPANEL_DISCOVER_V1";

    // Un socket per ogni scheda di rete (cosi' il broadcast esce da tutte), piu' uno generico
    // per il broadcast globale e per il simulatore sullo stesso PC.
    let mut socks: Vec<UdpSocket> = Vec::new();
    for (addr, bcast) in local_ipv4_networks() {
        if let Ok(s) = UdpSocket::bind(SocketAddr::from((addr, 0))) {
            let _ = s.set_broadcast(true);
            let _ = s.send_to(PROBE, SocketAddr::from((bcast, port)));
            let _ = s.send_to(PROBE, SocketAddr::from((Ipv4Addr::BROADCAST, port)));
            socks.push(s);
        }
    }
    if let Ok(s) = UdpSocket::bind("0.0.0.0:0") {
        let _ = s.set_broadcast(true);
        let _ = s.send_to(PROBE, SocketAddr::from((Ipv4Addr::BROADCAST, port)));
        let _ = s.send_to(PROBE, SocketAddr::from((Ipv4Addr::LOCALHOST, port)));
        socks.push(s);
    }
    for s in &socks {
        let _ = s.set_nonblocking(true);
    }

    let mut found = Vec::new();
    let mut seen_ips = BTreeSet::new();
    let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(150));

    while Instant::now() < deadline {
        let mut got_any = false;
        for s in &socks {
            let mut buf = [0u8; 512];
            while let Ok((n, src)) = s.recv_from(&mut buf) {
                got_any = true;
                let txt = String::from_utf8_lossy(&buf[..n]);
                let Ok(val) = serde_json::from_str::<serde_json::Value>(txt.trim()) else {
                    continue;
                };
                if val.get("discover").and_then(|v| v.as_str()) != Some("desk_panel_mp157") {
                    continue;
                }
                let ip = src.ip().to_string();
                if seen_ips.insert(ip.clone()) {
                    let host = val
                        .get("host")
                        .and_then(|v| v.as_str())
                        .unwrap_or("stm32mp157")
                        .to_string();
                    let p = val.get("port").and_then(|v| v.as_u64()).unwrap_or(port as u64) as u16;
                    found.push(DiscoveredBoard { ip, port: p, host });
                }
            }
        }
        if !got_any {
            thread::sleep(Duration::from_millis(10));
        }
    }

    // Priorita': 1) Vera board STM32MP157 su Wi-Fi/LAN, 2) Simulatore sullo stesso PC, 3) Loopback 127.0.0.1
    let my_host = System::host_name().unwrap_or_default();
    found.sort_by_key(|b| {
        (
            b.ip == "127.0.0.1",
            !my_host.is_empty() && b.host.eq_ignore_ascii_case(&my_host),
        )
    });
    found
}

// ------------------------------- Esecuzione Shortcuts su Windows
fn find_chrome_exe() -> Option<PathBuf> {
    let vars = ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData"];
    for v in vars {
        if let Ok(base) = env::var(v) {
            let p = PathBuf::from(base).join("Google\\Chrome\\Application\\chrome.exe");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub fn open_url_preferred(url: &str) {
    if let Some(chrome) = find_chrome_exe() {
        if Command::new(chrome).arg(url).spawn().is_ok() {
            return;
        }
    }
    unsafe {
        let u = to_wide(url);
        let _ = ShellExecuteW(None, w!("open"), PCWSTR(u.as_ptr()), None, None, SW_SHOWNORMAL);
    }
}

pub fn execute_shortcut(
    sc_id: &str,
    cfg: &AgentConfig,
    audio: &AudioController,
    media: &MediaWatcher,
) {
    let Some(item) = cfg.shortcuts.iter().find(|s| s.id == sc_id) else {
        return;
    };
    let target = item.target.trim();
    if target.is_empty() {
        return;
    }

    match item.kind.as_str() {
        "url" => open_url_preferred(target),
        "sys" => match target {
            "mute_master" => audio.toggle_mute("master"),
            "play_pause" => media.send_action("play_pause"),
            "screenclip" => unsafe {
                let u = to_wide("ms-screenclip:");
                let _ = ShellExecuteW(None, w!("open"), PCWSTR(u.as_ptr()), None, None, SW_SHOWNORMAL);
            },
            "sound_win" => unsafe {
                let u = to_wide("ms-settings:apps-volume");
                let _ = ShellExecuteW(None, w!("open"), PCWSTR(u.as_ptr()), None, None, SW_SHOWNORMAL);
            },
            "lock_pc" => unsafe {
                let _ = LockWorkStation();
            },
            "taskmgr" => {
                let _ = Command::new("taskmgr.exe").spawn();
            }
            _ => {}
        },
        "app" => unsafe {
            let u = to_wide(target);
            let _ = ShellExecuteW(None, w!("open"), PCWSTR(u.as_ptr()), None, None, SW_SHOWNORMAL);
        },
        _ => {}
    }
}

// ------------------------------- Pacchetto JSON Completo v1
#[derive(Serialize)]
pub struct PublicShortcut {
    pub id: String,
    pub title: String,
    pub sub: String,
}

#[derive(Serialize)]
pub struct CpuSection {
    pub load: f32,
    pub freq_mhz: Option<u64>,
    pub temp: Option<f32>,
    pub cores: Vec<u8>,
}

#[derive(Serialize)]
pub struct RamSection {
    pub used_pct: f32,
    pub used_gb: f32,
    pub total_gb: f32,
}

#[derive(Serialize)]
pub struct NetSection {
    pub up_kbps: f32,
    pub down_kbps: f32,
    pub ping_ms: Option<i32>,
    pub ping_loss: bool,
}

#[derive(Serialize)]
pub struct DiskSection {
    pub read_mbps: Option<f32>,
    pub write_mbps: Option<f32>,
    pub sys_used_pct: Option<f32>,
}

#[derive(Serialize)]
pub struct MetricsPacket {
    pub v: i32,
    pub host: String,
    pub ts: f64,
    pub tz_off: i32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub token: String,
    pub cpu: CpuSection,
    pub ram: RamSection,
    pub gpu: Option<GpuMetrics>,
    pub net: NetSection,
    pub disk: DiskSection,
    pub battery: Option<serde_json::Value>,
    pub media: Option<MediaMetrics>,
    pub weather: Option<WeatherMetrics>,
    pub audio: Vec<AudioChannel>,
    pub shortcuts: Vec<PublicShortcut>,
}

pub struct Sampler {
    host: String,
    sys: System,
    networks: Networks,
    disks: Disks,
    nvml: Option<NvmlReader>,
    t_prev: Instant,
    disk_io_prev: Option<(u64, u64)>,
}

impl Sampler {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_cpu_all();
        let networks = Networks::new_with_refreshed_list();
        let disks = Disks::new_with_refreshed_list();
        let host = System::host_name().unwrap_or_else(|| "DESKTOP".into());
        Self {
            host,
            sys,
            networks,
            disks,
            nvml: NvmlReader::try_new(),
            t_prev: Instant::now(),
            disk_io_prev: read_disk_io_bytes(),
        }
    }

    pub fn sample(
        &mut self,
        cfg: &AgentConfig,
        media: &MediaWatcher,
        weather: &WeatherWatcher,
        audio: &AudioController,
        cpu_temp_reader: &PawnIOCpuTempReader,
        ping_watcher: &PingWatcher,
    ) -> MetricsPacket {
        let now = Instant::now();
        let dt = now.duration_since(self.t_prev).as_secs_f64().max(1e-3);
        self.t_prev = now;

        self.sys.refresh_cpu_all();
        self.sys.refresh_memory();
        self.networks.refresh();
        self.disks.refresh();

        let cpus = self.sys.cpus();
        let cpu_load = if cpus.is_empty() {
            0.0
        } else {
            let sum: f32 = cpus.iter().map(|c| c.cpu_usage()).sum();
            ((sum / cpus.len() as f32) * 10.0).round() / 10.0
        };
        let freq_mhz = cpus.first().map(|c| c.frequency()).filter(|&f| f > 0);
        let cores: Vec<u8> = cpus
            .iter()
            .take(32)
            .map(|c| c.cpu_usage().round().clamp(0.0, 100.0) as u8)
            .collect();

        let total_mem = self.sys.total_memory() as f64;
        let used_mem = self.sys.used_memory() as f64;
        let total_gb = ((total_mem / 1073741824.0) * 100.0).round() as f32 / 100.0;
        let used_gb = ((used_mem / 1073741824.0) * 100.0).round() as f32 / 100.0;
        let used_pct = if total_mem > 0.0 {
            ((used_mem * 100.0 / total_mem) * 10.0).round() as f32 / 10.0
        } else {
            0.0
        };

        let mut rx_bytes: u64 = 0;
        let mut tx_bytes: u64 = 0;
        for (_name, data) in &self.networks {
            rx_bytes += data.received();
            tx_bytes += data.transmitted();
        }
        let down_kbps = (((rx_bytes as f64 * 8.0 / 1000.0) / dt) * 10.0).round() as f32 / 10.0;
        let up_kbps = (((tx_bytes as f64 * 8.0 / 1000.0) / dt) * 10.0).round() as f32 / 10.0;
        let (ping_ms, ping_loss) = ping_watcher.get();

        let cur_io = read_disk_io_bytes();
        let (read_mbps, write_mbps) = match (cur_io, self.disk_io_prev) {
            (Some((cr, cw)), Some((pr, pw))) => {
                let r = ((cr.saturating_sub(pr) as f64 / 1048576.0 / dt) * 100.0).round() as f32 / 100.0;
                let w = ((cw.saturating_sub(pw) as f64 / 1048576.0 / dt) * 100.0).round() as f32 / 100.0;
                (Some(r), Some(w))
            }
            _ => (None, None),
        };
        self.disk_io_prev = cur_io;

        let mut sys_used_pct = None;
        for d in self.disks.list() {
            let mp = d.mount_point().to_string_lossy();
            if mp.eq_ignore_ascii_case("C:\\") || mp == "/" {
                let tot = d.total_space() as f64;
                let avail = d.available_space() as f64;
                if tot > 0.0 {
                    sys_used_pct = Some((((tot - avail) * 100.0 / tot) * 10.0).round() as f32 / 10.0);
                }
                break;
            }
        }

        let audio_chs = audio.get_channels();
        let mut media_info = media.get(true);
        if let Some(ref mut m) = media_info {
            if let Some(ch) = audio.find_channel_for_app(&m.app) {
                m.vol_id = Some(ch.id);
                m.vol_name = Some(ch.name);
                m.vol = Some(ch.vol);
                m.mute = Some(ch.mute);
            }
        } else if let Some(mch) = audio_chs.first() {
            media_info = Some(MediaMetrics {
                vol_id: Some(mch.id.clone()),
                vol_name: Some(mch.name.clone()),
                vol: Some(mch.vol),
                mute: Some(mch.mute),
                ..Default::default()
            });
        }

        let shortcuts = cfg
            .shortcuts
            .iter()
            .take(8)
            .map(|s| PublicShortcut {
                id: s.id.clone(),
                title: s.title.clone(),
                sub: s.sub.clone(),
            })
            .collect();

        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| (d.as_secs_f64() * 1000.0).round() / 1000.0)
            .unwrap_or(0.0);

        MetricsPacket {
            v: 1,
            host: self.host.clone(),
            ts,
            tz_off: local_utc_offset_seconds(),
            token: cfg.lan_token.clone(),
            cpu: CpuSection {
                load: cpu_load,
                freq_mhz,
                temp: cpu_temp_reader.read(),
                cores,
            },
            ram: RamSection {
                used_pct,
                used_gb,
                total_gb,
            },
            gpu: self.nvml.as_ref().map(|n| n.read()),
            net: NetSection {
                up_kbps,
                down_kbps,
                ping_ms,
                ping_loss,
            },
            disk: DiskSection {
                read_mbps,
                write_mbps,
                sys_used_pct,
            },
            battery: None,
            media: media_info,
            weather: weather.get(),
            audio: audio_chs,
            shortcuts,
        }
    }
}
