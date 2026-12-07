use crate::audio::{AudioChannel, AudioController};
use crate::supervise::{spawn_supervised, LockExt};
use crate::config::{AgentConfig, DiscoveredBoard};
use crate::discovery_logic::group_boards;
use crate::gaming::{GamingMetrics, GamingSummary, GamingTracker};
use crate::media::{MediaMetrics, MediaWatcher};
use crate::notifications::{is_local_night_active, local_minutes_now, NotifyEvent, NotifyWatcher};
use crate::nvml::{GpuMetrics, GpuProcessEntry, NvmlReader};
use crate::weather::{WeatherMetrics, WeatherWatcher};

use serde::Serialize;
use std::collections::HashMap;
use std::env;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{Disks, Networks, ProcessesToUpdate, System};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Ioctl::IOCTL_DISK_PERFORMANCE;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterValue,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

#[repr(C)]
struct LastInputInfo {
    cb_size: u32,
    dw_time: u32,
}

#[link(name = "user32")]
extern "system" {
    fn LockWorkStation() -> i32;
    fn GetLastInputInfo(plii: *mut LastInputInfo) -> i32;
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
    fn GetTickCount() -> u32;
}

pub fn system_idle_seconds() -> u32 {
    unsafe {
        let mut lii = LastInputInfo {
            cb_size: std::mem::size_of::<LastInputInfo>() as u32,
            dw_time: 0,
        };
        if GetLastInputInfo(&mut lii) == 0 {
            return 0;
        }
        GetTickCount().wrapping_sub(lii.dw_time) / 1000
    }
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
        spawn_supervised("ping", move || {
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
                    let mut g = st.lock_ok();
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
        *self.state.lock_ok()
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

// ------------------------------- Lettura I/O Disco Windows (tutti i dischi fisici)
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

/// Byte letti/scritti dall'avvio da un disco fisico (\\.\PhysicalDriveN)
fn read_drive_io_bytes(idx: u32) -> Option<(u64, u64)> {
    let path = to_wide(&format!("\\\\.\\PhysicalDrive{}", idx));
    unsafe {
        let h = CreateFileW(
            PCWSTR(path.as_ptr()),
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

/// Numeri dei dischi fisici presenti (possono esserci buchi, per esempio un disco USB tolto)
fn scan_physical_drives() -> Vec<u32> {
    (0..16).filter(|&i| read_drive_io_bytes(i).is_some()).collect()
}

/// Somma dei byte letti/scritti da tutti i dischi elencati
fn read_disk_io_total(ids: &[u32]) -> Option<(u64, u64)> {
    let mut any = false;
    let (mut r, mut w) = (0u64, 0u64);
    for &i in ids {
        if let Some((dr, dw)) = read_drive_io_bytes(i) {
            r = r.saturating_add(dr);
            w = w.saturating_add(dw);
            any = true;
        }
    }
    any.then_some((r, w))
}

// ------------------------------- Frequenza CPU reale (contatore PDH, senza privilegi)

/// "% Processor Performance" e' la frequenza attuale in percentuale di quella base, lo stesso
/// dato che usa Gestione attivita': frequenza reale = base x percentuale / 100.
struct CpuPerfCounter {
    query: isize,
    counter: isize,
}

impl CpuPerfCounter {
    fn new() -> Option<Self> {
        unsafe {
            let mut query: isize = 0;
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return None;
            }
            let mut counter: isize = 0;
            if PdhAddEnglishCounterW(
                query,
                w!("\\Processor Information(_Total)\\% Processor Performance"),
                0,
                &mut counter,
            ) != 0
            {
                let _ = PdhCloseQuery(query);
                return None;
            }
            // Contatore a due campioni: il primo serve solo da riferimento
            let _ = PdhCollectQueryData(query);
            Some(Self { query, counter })
        }
    }

    fn read_pct(&self) -> Option<f64> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let mut v = PDH_FMT_COUNTERVALUE::default();
            if PdhGetFormattedCounterValue(self.counter, PDH_FMT_DOUBLE, None, &mut v) != 0 {
                return None;
            }
            let pct = v.Anonymous.doubleValue;
            (pct.is_finite() && pct > 1.0 && pct < 400.0).then_some(pct)
        }
    }
}

impl Drop for CpuPerfCounter {
    fn drop(&mut self) {
        unsafe {
            let _ = PdhCloseQuery(self.query);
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

    let mut raw: Vec<(String, u16, String)> = Vec::new();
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
                let host = val
                    .get("host")
                    .and_then(|v| v.as_str())
                    .unwrap_or("stm32mp157")
                    .to_string();
                let p = val.get("port").and_then(|v| v.as_u64()).unwrap_or(port as u64) as u16;
                raw.push((ip, p, host));
            }
        }
        if !got_any {
            thread::sleep(Duration::from_millis(10));
        }
    }

    // Una voce per board (Wi-Fi e USB insieme). Priorita': board vera prima del simulatore sullo stesso PC
    let my_host = System::host_name().unwrap_or_default();
    group_boards(&raw, &my_host)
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
            "mic_mute" => audio.toggle_mute("mic"),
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
    pub icon: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub active: bool,
}

#[derive(Serialize)]
pub struct CpuSection {
    pub load: f32,
    pub freq_mhz: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temp: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power_w: Option<f32>,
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

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DetailMode {
    None,
    Cpu,
    Gpu,
}

#[derive(Clone, Debug, Serialize)]
pub struct CpuProcessEntry {
    pub n: String,
    pub v: f32,
}

#[derive(Serialize)]
pub struct MetricsPacket {
    pub v: i32,
    pub host: String,
    pub ts: f64,
    pub tz_off: i32,
    pub idle_s: u32,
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
    pub gaming: GamingMetrics,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gaming_summary: Option<GamingSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notify: Option<NotifyEvent>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cpu_procs: Vec<CpuProcessEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gpu_procs: Vec<GpuProcessEntry>,
}

pub struct Sampler {
    host: String,
    sys: System,
    networks: Networks,
    disks: Disks,
    nvml: Option<NvmlReader>,
    gaming: GamingTracker,
    pending_summary: Option<(GamingSummary, Instant)>,
    notify_watcher: NotifyWatcher,
    t_prev: Instant,
    disk_io_prev: Option<(u64, u64)>,
    disk_ids: Vec<u32>,
    disk_scan_at: Instant,
    cpu_perf: Option<CpuPerfCounter>,
    last_proc_poll: Instant,
    cached_cpu_procs: Vec<CpuProcessEntry>,
    cached_gpu_procs: Vec<GpuProcessEntry>,
}

impl Sampler {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_cpu_all();
        let networks = Networks::new_with_refreshed_list();
        let disks = Disks::new_with_refreshed_list();
        let host = System::host_name().unwrap_or_else(|| "DESKTOP".into());
        let disk_ids = scan_physical_drives();
        Self {
            host,
            sys,
            networks,
            disks,
            nvml: NvmlReader::try_new(),
            gaming: GamingTracker::new(),
            pending_summary: None,
            notify_watcher: NotifyWatcher::new(),
            t_prev: Instant::now(),
            disk_io_prev: read_disk_io_total(&disk_ids),
            disk_ids,
            disk_scan_at: Instant::now(),
            cpu_perf: CpuPerfCounter::new(),
            last_proc_poll: Instant::now() - Duration::from_secs(5),
            cached_cpu_procs: Vec::new(),
            cached_gpu_procs: Vec::new(),
        }
    }

    pub fn ack_gaming_summary_sent(&mut self, id: u32) {
        if self
            .pending_summary
            .as_ref()
            .map(|(s, _)| s.id == id)
            .unwrap_or(false)
        {
            self.pending_summary = None;
        }
    }

    pub fn ack_notify_sent(&mut self, id: u64) {
        self.notify_watcher.ack_sent(id);
    }

    pub fn sample(
        &mut self,
        cfg: &AgentConfig,
        media: &MediaWatcher,
        weather: &WeatherWatcher,
        audio: &AudioController,
        ping_watcher: &PingWatcher,
        detail_mode: DetailMode,
        standby: bool,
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
        // sysinfo riporta la frequenza base: quella reale si ricava dal contatore PDH
        let base_mhz = cpus.first().map(|c| c.frequency()).filter(|&f| f > 0);
        let freq_mhz = match (base_mhz, self.cpu_perf.as_ref().and_then(|p| p.read_pct())) {
            (Some(base), Some(pct)) => Some(((base as f64) * pct / 100.0).round() as u64),
            (base, _) => base,
        };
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

        // Elenco dei dischi riletto ogni minuto (dischi USB collegati o tolti)
        if self.disk_scan_at.elapsed() >= Duration::from_secs(60) {
            let ids = scan_physical_drives();
            if ids != self.disk_ids {
                self.disk_ids = ids;
                self.disk_io_prev = None; // il primo campione dopo il cambio non e' confrontabile
            }
            self.disk_scan_at = Instant::now();
        }
        let cur_io = read_disk_io_total(&self.disk_ids);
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
        let mut media_info = media.get(!standby);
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

        let master_muted = audio_chs.first().map(|c| c.mute).unwrap_or(false);
        let has_mic_sc = cfg
            .shortcuts
            .iter()
            .take(8)
            .any(|s| s.kind == "sys" && s.target == "mic_mute");
        let mic_muted = if has_mic_sc {
            AudioController::is_mic_muted()
        } else {
            false
        };
        let shortcuts = cfg
            .shortcuts
            .iter()
            .take(8)
            .map(|s| PublicShortcut {
                id: s.id.clone(),
                title: s.title.clone(),
                sub: s.sub.clone(),
                icon: if s.icon.is_empty() {
                    crate::config::default_shortcut_icon(&s.kind, &s.target, &s.title).to_string()
                } else {
                    s.icon.clone()
                },
                active: (s.kind == "sys" && s.target == "mute_master" && master_muted)
                    || (s.kind == "sys" && s.target == "mic_mute" && mic_muted),
            })
            .collect();

        let mahm = crate::afterburner::read_live_mahm();
        let cur_cpu_temp = mahm.and_then(|m| m.temp_c);
        let cur_cpu_power_w = mahm.and_then(|m| m.power_w);
        let gpu = self.nvml.as_ref().map(|n| n.read());
        let gaming = self.gaming.poll(
            cur_cpu_temp,
            gpu.as_ref().and_then(|g| g.load),
            gpu.as_ref().and_then(|g| g.temp.map(|t| t as f32)),
            cfg.board.gaming_fps_window,
            !standby,
        );
        if let Some(gs) = self.gaming.take_pending_summary() {
            self.pending_summary = Some((gs, Instant::now()));
        }
        if self
            .pending_summary
            .as_ref()
            .map(|(_, at)| at.elapsed() > Duration::from_secs(30))
            .unwrap_or(false)
        {
            self.pending_summary = None;
        }
        let gaming_summary = if cfg.board.gaming_summary {
            self.pending_summary.as_ref().map(|(s, _)| s.clone())
        } else {
            None
        };
        let is_night = is_local_night_active(&cfg.board, local_minutes_now());
        let notify = if standby {
            None
        } else {
            self.notify_watcher.peek_next(cfg, is_night, gaming.active)
        };

        let mut cpu_procs = Vec::new();
        let mut gpu_procs = Vec::new();
        let eff_detail = if standby { DetailMode::None } else { detail_mode };
        match eff_detail {
            DetailMode::Cpu => {
                if self.last_proc_poll.elapsed() >= Duration::from_millis(950) {
                    self.last_proc_poll = Instant::now();
                    self.sys.refresh_processes(ProcessesToUpdate::All, true);
                    let n_cores = self.sys.cpus().len().max(1) as f32;
                    let mut by_name: HashMap<String, f32> = HashMap::new();
                    for (pid, proc_) in self.sys.processes() {
                        if pid.as_u32() == 0 {
                            continue;
                        }
                        let raw = proc_.name().to_string_lossy();
                        let low = raw.to_ascii_lowercase();
                        if low.contains("system idle") || low == "idle" {
                            continue;
                        }
                        let stem = raw
                            .strip_suffix(".exe")
                            .or_else(|| raw.strip_suffix(".EXE"))
                            .unwrap_or(&raw);
                        let clean: String = stem.chars().take(20).collect();
                        if clean.is_empty() {
                            continue;
                        }
                        let pct = proc_.cpu_usage() / n_cores;
                        if pct >= 0.1 {
                            let e = by_name.entry(clean).or_insert(0.0);
                            *e += pct;
                        }
                    }
                    let mut list: Vec<CpuProcessEntry> = by_name
                        .into_iter()
                        .map(|(n, v)| CpuProcessEntry {
                            n,
                            v: ((v * 10.0).round() / 10.0).min(100.0),
                        })
                        .collect();
                    list.sort_by(|a, b| b.v.total_cmp(&a.v).then_with(|| a.n.cmp(&b.n)));
                    list.truncate(5);
                    self.cached_cpu_procs = list;
                }
                cpu_procs = self.cached_cpu_procs.clone();
                self.cached_gpu_procs.clear();
            }
            DetailMode::Gpu => {
                if self.last_proc_poll.elapsed() >= Duration::from_millis(950) {
                    self.last_proc_poll = Instant::now();
                    self.cached_gpu_procs = self
                        .nvml
                        .as_ref()
                        .map(|n| n.top_vram_processes(5))
                        .unwrap_or_default();
                }
                gpu_procs = self.cached_gpu_procs.clone();
                self.cached_cpu_procs.clear();
            }
            DetailMode::None => {
                self.cached_cpu_procs.clear();
                self.cached_gpu_procs.clear();
            }
        }

        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| (d.as_secs_f64() * 1000.0).round() / 1000.0)
            .unwrap_or(0.0);

        MetricsPacket {
            v: 1,
            host: self.host.clone(),
            ts,
            tz_off: local_utc_offset_seconds(),
            idle_s: system_idle_seconds(),
            token: cfg.lan_token.clone(),
            cpu: CpuSection {
                load: cpu_load,
                freq_mhz,
                temp: cur_cpu_temp,
                power_w: cur_cpu_power_w,
                cores,
            },
            ram: RamSection {
                used_pct,
                used_gb,
                total_gb,
            },
            gpu,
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
            gaming,
            gaming_summary,
            notify,
            cpu_procs,
            gpu_procs,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_packet_includes_idle_s_and_omits_standby_heavy_fields() {
        let _ = system_idle_seconds();
        let pkt = MetricsPacket {
            v: 1,
            host: "DESKTOP-PRO".into(),
            ts: 1700000001.0,
            tz_off: 3600,
            idle_s: 42,
            token: String::new(),
            cpu: CpuSection {
                load: 12.0,
                freq_mhz: Some(3600),
                temp: Some(48.0),
                power_w: Some(25.4),
                cores: vec![10, 14],
            },
            ram: RamSection {
                used_pct: 40.0,
                used_gb: 12.8,
                total_gb: 32.0,
            },
            gpu: None,
            net: NetSection {
                up_kbps: 10.0,
                down_kbps: 20.0,
                ping_ms: Some(15),
                ping_loss: false,
            },
            disk: DiskSection {
                read_mbps: None,
                write_mbps: None,
                sys_used_pct: Some(55.0),
            },
            battery: None,
            media: None,
            weather: None,
            audio: Vec::new(),
            shortcuts: Vec::new(),
            gaming: GamingMetrics::default(),
            gaming_summary: None,
            notify: None,
            cpu_procs: Vec::new(),
            gpu_procs: Vec::new(),
        };
        let s = serde_json::to_string(&pkt).expect("serialize metrics packet");
        assert!(s.contains("\"idle_s\":42"));
        assert!(s.contains("\"temp\":48.0"));
        assert!(s.contains("\"power_w\":25.4"));
        assert!(!s.contains("cpu_procs"));
        assert!(!s.contains("gpu_procs"));
        assert!(!s.contains("\"notify\""));
    }

    #[test]
    fn cpu_section_omits_temp_and_power_when_none() {
        let sec = CpuSection {
            load: 15.5,
            freq_mhz: Some(4100),
            temp: None,
            power_w: None,
            cores: vec![10, 20],
        };
        let js = serde_json::to_string(&sec).expect("serialize CpuSection");
        assert!(!js.contains("\"temp\""));
        assert!(!js.contains("\"power_w\""));

        let sec_full = CpuSection {
            load: 15.5,
            freq_mhz: Some(4100),
            temp: Some(45.2),
            power_w: Some(28.6),
            cores: vec![10, 20],
        };
        let js_full = serde_json::to_string(&sec_full).expect("serialize CpuSection with sensors");
        assert!(js_full.contains("\"temp\":45.2"));
        assert!(js_full.contains("\"power_w\":28.6"));
    }

    #[test]
    fn standby_gaming_poll_skips_rtss_cleanly() {
        let mut tracker = GamingTracker::new();
        let g = tracker.poll(Some(50.0), Some(10), Some(42.0), 1, false);
        assert!(!g.rtss);
    }
}
