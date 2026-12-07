use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
};

pub const IPC_PORT: u16 = 18765;
pub const DEFAULT_BOARD_PORT: u16 = 7777;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShortcutItem {
    pub id: String,
    pub title: String,
    pub sub: String,
    pub kind: String, // "url", "sys", "app"
    pub target: String,
    #[serde(default)]
    pub icon: String,
}

pub fn default_shortcut_icon(kind: &str, target: &str, title: &str) -> &'static str {
    let low_t = target.to_ascii_lowercase();
    let low_n = title.to_ascii_lowercase();
    match kind {
        "sys" => match target {
            "mic_mute" => "mic",
            "mute_master" => "vol",
            "play_pause" | "next_track" => "play",
            "screenclip" => "crop",
            "lock_pc" => "lock",
            "taskmgr" => "pulse",
            "sound_win" => "gear",
            _ => "gear",
        },
        "url" => {
            if low_t.contains("discord") || low_n.contains("discord") || low_t.contains("slack") || low_t.contains("teams") {
                "chat"
            } else if low_t.contains("music.youtube") || low_t.contains("spotify") || low_n.contains("music") {
                "music"
            } else if low_t.contains("youtube") || low_t.contains("twitch") || low_t.contains("netflix") {
                "video"
            } else if low_t.contains("github") || low_t.contains("gitlab") {
                "code"
            } else {
                "globe"
            }
        }
        "app" => {
            if low_t.contains("explorer") || low_n.contains("cartella") || low_n.contains("esplora") {
                "folder"
            } else if low_t.contains("steam") || low_t.contains("game") || low_n.contains("game") || low_n.contains("gioco") {
                "gamepad"
            } else if low_t.contains("code") || low_t.contains("devenv") || low_t.contains("idea") {
                "code"
            } else if low_t.contains("wt") || low_t.contains("cmd") || low_t.contains("powershell") {
                "terminal"
            } else if low_t.contains("spotify") {
                "music"
            } else if low_t.contains("discord") {
                "chat"
            } else {
                "display"
            }
        }
        _ => "globe",
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoardSettings {
    pub theme: i32,        // 0 = Chiaro, 1 = Scuro, 2 = Automatico
    pub accent: i32,       // 0..5 (Ghiaccio, Salvia, Ambra, Lavanda, Grafite, Borgogna)
    pub lang: i32,         // 0 = IT, 1 = EN
    pub brightness: i32,   // 20..100
    pub auto_ambient: i32, // 0 = Mai, 1 = 5m, 2 = 15m, 3 = No PC
    pub warn_temp_c: i32,  // 75, 80, 85
    pub interval_idx: i32, // 0 = 0.5s, 1 = 1.0s, 2 = 2.0s
    pub flip_180: bool,
    #[serde(default)]
    pub user1_mic: bool,   // false = Muto Master, true = Muto Microfono
    #[serde(default)]
    pub night_enabled: bool,
    #[serde(default = "default_night_start")]
    pub night_start_min: i32, // 23:00 = 1380
    #[serde(default = "default_night_end")]
    pub night_end_min: i32,   // 07:00 = 420
    #[serde(default = "default_night_bright")]
    pub night_brightness: i32, // 10..80
    #[serde(default = "default_true")]
    pub gaming_auto_open: bool,
    #[serde(default)]
    pub gaming_full_bright: bool,
    #[serde(default = "default_fps_win")]
    pub gaming_fps_window: i32, // 0 = 5s, 1 = 30s, 2 = Sessione
    #[serde(default = "default_true")]
    pub gaming_summary: bool,   // Mostra riepilogo fine partita per 10 s
}

fn default_night_start() -> i32 {
    23 * 60
}
fn default_night_end() -> i32 {
    7 * 60
}
fn default_night_bright() -> i32 {
    20
}
fn default_fps_win() -> i32 {
    1
}

impl Default for BoardSettings {
    fn default() -> Self {
        Self {
            theme: 0,
            accent: 0,
            lang: 0,
            brightness: 100,
            auto_ambient: 0,
            warn_temp_c: 80,
            interval_idx: 0,
            flip_180: false,
            user1_mic: false,
            night_enabled: false,
            night_start_min: default_night_start(),
            night_end_min: default_night_end(),
            night_brightness: default_night_bright(),
            gaming_auto_open: true,
            gaming_full_bright: false,
            gaming_fps_window: default_fps_win(),
            gaming_summary: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AgentConfig {
    #[serde(default = "default_true")]
    pub auto_discover: bool,
    #[serde(default = "default_target")]
    pub board_target: String,
    #[serde(default)]
    pub lan_token: String,
    #[serde(default = "default_pc_power_sync")]
    pub pc_power_sync: i32, // 0 = Off, 1 = StandBy attenuato, 2 = Buio totale (0%)
    #[serde(default = "default_city")]
    pub city: String,
    /// Regione, paese e coordinate della citta' scelta (vuoti nelle configurazioni vecchie:
    /// l'agent li completa da solo cercando il nome al primo avvio)
    #[serde(default)]
    pub city_admin1: String,
    #[serde(default)]
    pub city_country: String,
    #[serde(default)]
    pub city_lat: Option<f64>,
    #[serde(default)]
    pub city_lon: Option<f64>,
    #[serde(default = "default_interval")]
    pub interval: f64,
    #[serde(default = "default_shortcuts")]
    pub shortcuts: Vec<ShortcutItem>,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default)]
    pub auto_update_board: bool,
    #[serde(default)]
    pub app_lang: i32, // 0 = Automatica (Windows), 1 = Italiano, 2 = English
    #[serde(default)]
    pub notify_enabled: bool,
    #[serde(default)]
    pub notify_allowed_apps: Vec<String>,
    #[serde(default)]
    pub notify_app_only: bool,
    #[serde(default = "default_true")]
    pub notify_mute_night: bool,
    #[serde(default = "default_true")]
    pub notify_mute_gaming: bool,
    #[serde(default)]
    pub board: BoardSettings,
}

fn default_true() -> bool {
    true
}
fn default_pc_power_sync() -> i32 {
    1
}
fn default_target() -> String {
    format!("127.0.0.1:{}", DEFAULT_BOARD_PORT)
}
fn default_city() -> String {
    "Catania".to_string()
}
fn default_interval() -> f64 {
    0.5
}

pub fn default_shortcuts_for_lang(lang: crate::i18n::AppLang) -> Vec<ShortcutItem> {
    let (mic_t, shot_t, lock_t, sys_sub) = match lang {
        crate::i18n::AppLang::It => ("Muto microfono", "Screenshot", "Blocca PC", "Sistema"),
        crate::i18n::AppLang::En => ("Mic mute", "Screenshot", "Lock PC", "System"),
    };
    vec![
        ShortcutItem { id: "sc_1".into(), title: "Discord".into(),  sub: "Chrome".into(),        kind: "url".into(), target: "https://discord.com/app".into(), icon: "chat".into() },
        ShortcutItem { id: "sc_2".into(), title: "Reddit".into(),   sub: "Chrome".into(),        kind: "url".into(), target: "https://www.reddit.com".into(), icon: "globe".into() },
        ShortcutItem { id: "sc_3".into(), title: "YouTube Music".into(), sub: "Chrome".into(),   kind: "url".into(), target: "https://music.youtube.com".into(), icon: "music".into() },
        ShortcutItem { id: "sc_4".into(), title: "YouTube".into(),  sub: "Chrome".into(),        kind: "url".into(), target: "https://www.youtube.com".into(), icon: "video".into() },
        ShortcutItem { id: "sc_5".into(), title: "GitHub".into(),   sub: "Chrome".into(),        kind: "url".into(), target: "https://github.com".into(), icon: "code".into() },
        ShortcutItem { id: "sc_6".into(), title: mic_t.into(),      sub: sys_sub.into(),         kind: "sys".into(), target: "mic_mute".into(), icon: "mic".into() },
        ShortcutItem { id: "sc_7".into(), title: shot_t.into(),     sub: "Win + Shift + S".into(), kind: "sys".into(), target: "screenclip".into(), icon: "crop".into() },
        ShortcutItem { id: "sc_8".into(), title: lock_t.into(),     sub: "Win + L".into(),       kind: "sys".into(), target: "lock_pc".into(), icon: "lock".into() },
    ]
}

pub fn default_shortcuts() -> Vec<ShortcutItem> {
    default_shortcuts_for_lang(crate::i18n::detect_windows_ui_lang())
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            auto_discover: true,
            board_target: default_target(),
            lan_token: String::new(),
            pc_power_sync: default_pc_power_sync(),
            city: default_city(),
            city_admin1: String::new(),
            city_country: String::new(),
            city_lat: None,
            city_lon: None,
            interval: default_interval(),
            shortcuts: default_shortcuts(),
            auto_check_updates: true,
            auto_update_board: false,
            app_lang: 0,
            notify_enabled: false,
            notify_allowed_apps: Vec::new(),
            notify_app_only: false,
            notify_mute_night: true,
            notify_mute_gaming: true,
            board: BoardSettings::default(),
        }
    }
}

impl AgentConfig {
    pub fn weather_location(&self) -> crate::weather::WeatherLocation {
        crate::weather::WeatherLocation {
            name: self.city.clone(),
            coords: self.city_lat.zip(self.city_lon),
        }
    }

    /// Salva la citta' trovata dalla ricerca (nome, regione, paese, coordinate)
    pub fn set_city_from(&mut self, c: &crate::weather::CitySearchResult) {
        self.city = c.name.clone();
        self.city_admin1 = c.admin1.clone();
        self.city_country = c.country.clone();
        self.city_lat = Some(c.latitude);
        self.city_lon = Some(c.longitude);
    }

    /// Solo il nome (comando "set_city" dalla board): le coordinate si ritrovano cercandolo
    pub fn set_city_name_only(&mut self, name: &str) {
        self.city = name.to_string();
        self.city_admin1.clear();
        self.city_country.clear();
        self.city_lat = None;
        self.city_lon = None;
    }

    pub fn normalize(&mut self) {
        self.lan_token = self
            .lan_token
            .trim()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(22)
            .collect();
        self.pc_power_sync = self.pc_power_sync.clamp(0, 2);
        let defs = default_shortcuts();
        self.shortcuts.truncate(8);
        for (i, item) in self.shortcuts.iter_mut().enumerate() {
            item.id = format!("sc_{}", i + 1);
            item.title = item.title.chars().take(28).collect();
            item.sub = item.sub.chars().take(18).collect();
            if item.icon.trim().is_empty() {
                item.icon = default_shortcut_icon(&item.kind, &item.target, &item.title).to_string();
            } else {
                item.icon = item.icon.trim().to_ascii_lowercase().chars().take(15).collect();
            }
        }
        while self.shortcuts.len() < 8 {
            let idx = self.shortcuts.len();
            let mut d = defs[idx].clone();
            d.id = format!("sc_{}", idx + 1);
            self.shortcuts.push(d);
        }
        self.interval = self.interval.clamp(0.2, 5.0);
        if self.city.trim().is_empty() {
            self.city = "Catania".to_string();
            self.city_lat = None;
            self.city_lon = None;
        }
        let coords_ok = matches!((self.city_lat, self.city_lon),
            (Some(la), Some(lo)) if (-90.0..=90.0).contains(&la) && (-180.0..=180.0).contains(&lo));
        if !coords_ok {
            self.city_lat = None;
            self.city_lon = None;
        }
        self.board.brightness = self.board.brightness.clamp(20, 100);
        self.board.accent = self.board.accent.clamp(0, 5);
        self.board.theme = self.board.theme.clamp(0, 2);
        self.board.lang = self.board.lang.clamp(0, 1);
        self.board.auto_ambient = self.board.auto_ambient.clamp(0, 3);
        if ![75, 80, 85].contains(&self.board.warn_temp_c) {
            self.board.warn_temp_c = 80;
        }
        self.board.interval_idx = self.board.interval_idx.clamp(0, 2);
        self.board.night_start_min = self.board.night_start_min.clamp(0, 23 * 60 + 59);
        self.board.night_end_min = self.board.night_end_min.clamp(0, 23 * 60 + 59);
        self.board.night_brightness = self.board.night_brightness.clamp(10, 80);
        self.board.gaming_fps_window = self.board.gaming_fps_window.clamp(0, 2);
        self.app_lang = self.app_lang.clamp(0, 2);
        self.notify_allowed_apps = self
            .notify_allowed_apps
            .iter()
            .map(|s| s.trim().chars().take(32).collect::<String>())
            .filter(|s| !s.is_empty())
            .take(24)
            .collect();
    }
}

/// Cartella dei file dell'agent (%APPDATA%\DeskPanelMP157), creata se manca
pub fn config_dir() -> PathBuf {
    if let Ok(appdata) = env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join("DeskPanelMP157");
        let _ = fs::create_dir_all(&dir);
        return dir;
    }
    PathBuf::from(".")
}

pub fn config_file_path() -> PathBuf {
    config_dir().join("agent_config.json")
}

pub fn load_config() -> AgentConfig {
    let primary = config_file_path();
    if let Ok(txt) = fs::read_to_string(&primary) {
        if let Ok(mut cfg) = serde_json::from_str::<AgentConfig>(&txt) {
            cfg.normalize();
            return cfg;
        }
    }

    // Migrazione automatica da eventuale agent_config.json nella cartella corrente o superiore
    let fallbacks = [
        PathBuf::from("agent_config.json"),
        env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("agent_config.json")))
            .unwrap_or_default(),
    ];
    for fb in fallbacks {
        if fb.exists() {
            if let Ok(txt) = fs::read_to_string(&fb) {
                if let Ok(mut cfg) = serde_json::from_str::<AgentConfig>(&txt) {
                    cfg.normalize();
                    save_config(&cfg);
                    return cfg;
                }
            }
        }
    }

    let mut def = AgentConfig::default();
    def.normalize();
    save_config(&def);
    def
}

pub fn save_config(cfg: &AgentConfig) {
    let path = config_file_path();
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(path, json);
    }
}

/// Rimuove i file residui delle versioni precedenti in %APPDATA%\DeskPanelMP157 (senza privilegi).
pub fn cleanup_legacy_cpu_temp_files() {
    let dir = config_dir();
    for name in [
        "cpu_temp_task.id",
        "cpu_temp_task.xml",
        "cpu_temp_task.done",
        "agent.pid",
    ] {
        let p = dir.join(name);
        if p.exists() {
            let _ = fs::remove_file(p);
        }
    }
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VAL_NAME: &str = "DeskPanelMP157";

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn is_autostart_enabled() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        let subkey = to_wide(RUN_KEY);
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let val_name = to_wide(RUN_VAL_NAME);
        let mut size: u32 = 0;
        let exists = RegQueryValueExW(
            hkey,
            PCWSTR(val_name.as_ptr()),
            None,
            None,
            None,
            Some(&mut size),
        )
        .is_ok()
            && size > 2;
        let _ = RegCloseKey(hkey);
        exists
    }
}

pub fn set_autostart_enabled(enable: bool) -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        let subkey = to_wide(RUN_KEY);
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let val_name = to_wide(RUN_VAL_NAME);
        let ok = if enable {
            if let Ok(exe) = env::current_exe() {
                let cmd = format!("\"{}\" --autostart", exe.display());
                let wide = to_wide(&cmd);
                let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), 0, REG_SZ, Some(bytes)).is_ok()
            } else {
                false
            }
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(PWSTR(val_name.as_ptr() as *mut u16).0));
            true
        };
        let _ = RegCloseKey(hkey);
        ok
    }
}

pub use crate::discovery_logic::DiscoveredBoard;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BoardDiag {
    pub valid: bool,
    pub fw: String,
    pub os: String,
    pub cpu_pct: i32,
    pub soc_temp: f32,
    pub ram_used_mb: i32,
    pub ram_total_mb: i32,
    pub uptime_s: u64,
    pub ip: String,
    pub iface: String,
    pub wifi_dbm: i32,
    #[serde(default)]
    pub wifi_ip: String,
    #[serde(default)]
    pub ssh_enabled: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FwOtaStatus {
    pub state: String, // "idle", "sending", "verifying", "done", "error"
    pub pct: u8,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LivePreview {
    pub cpu_load: f32,
    pub cpu_temp: Option<f32>,
    #[serde(default)]
    pub cpu_power_w: Option<f32>,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub gpu_name: String,
    pub gpu_load: Option<u32>,
    pub gpu_temp: Option<u32>,
    pub gpu_power_w: Option<f32>,
    pub vram_used_gb: Option<f32>,
    pub vram_total_gb: Option<f32>,
    pub net_down_kbps: f32,
    pub net_up_kbps: f32,
    pub ping_ms: Option<i32>,
    pub weather_summary: String,
    pub weather_city: String,
    pub weather_temp: Option<f32>,
    pub gaming: crate::gaming::GamingMetrics,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MultiPcStatus {
    pub own_host: String,
    pub standby: bool,
    pub pc_count: u8,
    pub active_pc: String,
    pub primary_pc: String,
    pub other_pc: String,
    pub other_pc_active: bool,
    pub other_pc_gaming: bool,
    pub rejected_msg: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DaemonSnapshot {
    pub connected: bool,
    pub active_target: String,
    pub autostart: bool,
    pub cfg: AgentConfig,
    pub discovered: Vec<DiscoveredBoard>,
    pub preview: LivePreview,
    pub board_diag: BoardDiag,
    pub bundled_fw_available: bool,
    pub bundled_fw_version: String,
    pub fw_ota: FwOtaStatus,
    #[serde(default)]
    pub wifi_scan: crate::board_setup::WifiScanState,
    #[serde(default)]
    pub wifi_setup: crate::board_setup::WifiSetupStatus,
    #[serde(default)]
    pub ssh_setup: crate::board_setup::SshSetupStatus,
    #[serde(default)]
    pub offer_setup_wizard: bool,
    #[serde(default)]
    pub app_update: crate::updater::AppUpdateStatus,
    #[serde(default)]
    pub multi_pc: MultiPcStatus,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_v130_config_with_legacy_cpu_temp_field() {
        let legacy_json = r#"{
            "auto_discover": true,
            "board_target": "192.168.1.135:7777",
            "cpu_temp": true,
            "interval": 0.5
        }"#;
        let mut cfg: AgentConfig =
            serde_json::from_str(legacy_json).expect("v1.3.0 config with cpu_temp must parse");
        cfg.normalize();
        assert_eq!(cfg.board_target, "192.168.1.135:7777");
        assert!((cfg.interval - 0.5).abs() < 1e-6);
    }
}
