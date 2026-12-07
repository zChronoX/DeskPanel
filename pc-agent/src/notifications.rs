//! Lettore sperimentale in sola lettura del database notifiche di Windows
//! (`%LOCALAPPDATA%\Microsoft\Windows\Notifications\wpndatabase.db`) tramite `winsqlite3.dll`.
//! Richiede zero privilegi amministrativi, non scrive mai notifiche su disco e resta spento di default.

use crate::config::{AgentConfig, BoardSettings};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::env;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows::core::{s, PCSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};

#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(lp_system_time: *mut LocalSystemTime);
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct LocalSystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

pub fn local_minutes_now() -> i32 {
    unsafe {
        let mut st = LocalSystemTime::default();
        GetLocalTime(&mut st);
        (st.hour as i32) * 60 + (st.minute as i32)
    }
}

pub fn is_local_night_active(b: &BoardSettings, cur_min: i32) -> bool {
    if !b.night_enabled {
        return false;
    }
    let st = b.night_start_min;
    let en = b.night_end_min;
    if st == en {
        return false;
    }
    if st > en {
        cur_min >= st || cur_min < en
    } else {
        cur_min >= st && cur_min < en
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct NotifyEvent {
    pub id: u64,
    pub app: String,
    pub title: String,
    pub body: String,
    pub kind: String, // "message", "call", "other"
}

pub const NOTIFY_PRESET_APPS: &[&str] = &[
    "Discord",
    "Teams",
    "WhatsApp",
    "Telegram",
    "Slack",
    "Outlook",
];

pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    if trimmed.is_empty() || max_chars == 0 {
        return String::new();
    }
    let count = trimmed.chars().count();
    if count <= max_chars {
        return trimmed.to_string();
    }
    let mut out: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
    while out.ends_with(char::is_whitespace) {
        out.pop();
    }
    out.push('…');
    out
}

pub fn friendly_app_name(primary_id: &str) -> String {
    let raw = primary_id.trim();
    if raw.is_empty() {
        return "Windows".into();
    }
    let low = raw.to_ascii_lowercase();
    if low.contains("discord") {
        return "Discord".into();
    }
    if low.contains("msteams") || low.contains("teams") {
        return "Teams".into();
    }
    if low.contains("whatsapp") {
        return "WhatsApp".into();
    }
    if low.contains("telegram") {
        return "Telegram".into();
    }
    if low.contains("slack") {
        return "Slack".into();
    }
    if low.contains("outlook") {
        return "Outlook".into();
    }
    if low.contains("signal") {
        return "Signal".into();
    }
    if low.contains("yourphone") || low.contains("phonelink") {
        return "Phone Link".into();
    }
    if low.contains("chrome") {
        return "Chrome".into();
    }
    if low.contains("msedge") || low.contains("edge") {
        return "Edge".into();
    }
    if low.contains("firefox") {
        return "Firefox".into();
    }
    if low.contains("steam") {
        return "Steam".into();
    }

    // Estrai nome leggibile da AUMID (`Publisher.AppName_hash!App`) o path `.exe`
    let before_bang = raw.split('!').next().unwrap_or(raw);
    let before_hash = before_bang.split('_').next().unwrap_or(before_bang);
    let tail = Path::new(before_hash)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(before_hash);
    let last_seg = tail.rsplit('.').next().unwrap_or(tail).trim();
    if last_seg.is_empty() {
        "Windows".into()
    } else {
        truncate_chars(last_seg, 24)
    }
}

fn unescape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        rest = &rest[pos..];
        if let Some(semi) = rest.find(';') {
            let ent = &rest[1..semi];
            let decoded: Option<char> = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32)
                }
                _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &rest[semi + 1..];
            } else {
                out.push('&');
                rest = &rest[1..];
            }
        } else {
            out.push_str(rest);
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn collapse_single_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Estrae (titolo, prima_riga_testo) da un payload XML Toast di Windows.
pub fn parse_toast_xml(xml: &str) -> (String, String) {
    let mut texts: Vec<String> = Vec::new();
    let mut cursor = xml;
    while let Some(start) = cursor.find("<text") {
        let after = &cursor[start + 5..];
        let Some(gt) = after.find('>') else { break };
        if gt > 0 && after.as_bytes()[gt - 1] == b'/' {
            cursor = &after[gt + 1..];
            continue;
        }
        let inner_start = &after[gt + 1..];
        if let Some(end) = inner_start.find("</text>") {
            let raw_val = &inner_start[..end];
            let first_line = raw_val
                .lines()
                .map(|l| collapse_single_line(&unescape_xml(l)))
                .find(|l| !l.is_empty())
                .unwrap_or_default();
            if !first_line.is_empty() {
                texts.push(first_line);
            }
            cursor = &inner_start[end + 7..];
        } else {
            break;
        }
        if texts.len() >= 4 {
            break;
        }
    }

    let title = texts.first().cloned().unwrap_or_default();
    let body = if texts.len() >= 2 {
        texts[1..].join(" — ")
    } else {
        String::new()
    };
    (title, body)
}

pub fn classify_kind(app: &str, xml: &str, title: &str, body: &str) -> &'static str {
    let xlow = xml.to_ascii_lowercase();
    let comb = format!(
        "{} {} {}",
        app.to_ascii_lowercase(),
        title.to_ascii_lowercase(),
        body.to_ascii_lowercase()
    );
    if xlow.contains("incomingcall")
        || xlow.contains("audiocall")
        || comb.contains("incoming call")
        || comb.contains("chiamata in arrivo")
        || comb.contains("voice call")
        || comb.contains("video call")
        || comb.contains("is calling")
        || comb.contains("ti sta chiamando")
    {
        return "call";
    }
    let alow = app.to_ascii_lowercase();
    if alow.contains("discord")
        || alow.contains("teams")
        || alow.contains("whatsapp")
        || alow.contains("telegram")
        || alow.contains("slack")
        || alow.contains("outlook")
        || alow.contains("signal")
        || alow.contains("phone link")
    {
        return "message";
    }
    "other"
}

pub fn app_is_allowed(app: &str, primary_id: &str, allowed_apps: &[String]) -> bool {
    if !allowed_apps.iter().any(|a| !a.trim().is_empty()) {
        return false;
    }
    let app_low = app.to_ascii_lowercase();
    let pid_low = primary_id.to_ascii_lowercase();
    allowed_apps.iter().any(|pat| {
        let p = pat.trim().to_ascii_lowercase();
        !p.is_empty() && (app_low == p || app_low.contains(&p) || pid_low.contains(&p))
    })
}

pub fn filter_and_build_notify(
    id: u64,
    primary_id: &str,
    xml: &str,
    cfg: &AgentConfig,
    is_night: bool,
    is_gaming: bool,
) -> Option<NotifyEvent> {
    if !cfg.notify_enabled || id == 0 {
        return None;
    }
    if cfg.notify_mute_gaming && is_gaming {
        return None;
    }
    if cfg.notify_mute_night && is_night {
        return None;
    }

    let app = friendly_app_name(primary_id);
    if !app_is_allowed(&app, primary_id, &cfg.notify_allowed_apps) {
        return None;
    }

    let (raw_title, raw_body) = parse_toast_xml(xml);
    let kind = classify_kind(&app, xml, &raw_title, &raw_body).to_string();

    let (title, body) = if cfg.notify_app_only {
        (String::new(), String::new())
    } else {
        (truncate_chars(&raw_title, 60), truncate_chars(&raw_body, 120))
    };

    Some(NotifyEvent {
        id,
        app: truncate_chars(&app, 28),
        title,
        body,
        kind,
    })
}

// --- Binding dinamico read-only a C:\Windows\System32\winsqlite3.dll ---
type SqliteDb = *mut c_void;
type SqliteStmt = *mut c_void;

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_OPEN_READONLY: c_int = 0x0000_0001;
const SQLITE_OPEN_URI: c_int = 0x0000_0040;

type FnOpenV2 = unsafe extern "C" fn(*const c_char, *mut SqliteDb, c_int, *const c_char) -> c_int;
type FnClose = unsafe extern "C" fn(SqliteDb) -> c_int;
type FnBusyTimeout = unsafe extern "C" fn(SqliteDb, c_int) -> c_int;
type FnPrepareV2 =
    unsafe extern "C" fn(SqliteDb, *const c_char, c_int, *mut SqliteStmt, *mut *const c_char) -> c_int;
type FnBindInt64 = unsafe extern "C" fn(SqliteStmt, c_int, i64) -> c_int;
type FnStep = unsafe extern "C" fn(SqliteStmt) -> c_int;
type FnColumnInt64 = unsafe extern "C" fn(SqliteStmt, c_int) -> i64;
type FnColumnText = unsafe extern "C" fn(SqliteStmt, c_int) -> *const u8;
type FnColumnBlob = unsafe extern "C" fn(SqliteStmt, c_int) -> *const c_void;
type FnColumnBytes = unsafe extern "C" fn(SqliteStmt, c_int) -> c_int;
type FnFinalize = unsafe extern "C" fn(SqliteStmt) -> c_int;

struct WinSqliteApi {
    _mod: HMODULE,
    open_v2: FnOpenV2,
    close: FnClose,
    busy_timeout: FnBusyTimeout,
    prepare_v2: FnPrepareV2,
    bind_int64: FnBindInt64,
    step: FnStep,
    column_int64: FnColumnInt64,
    column_text: FnColumnText,
    column_blob: FnColumnBlob,
    column_bytes: FnColumnBytes,
    finalize: FnFinalize,
}

unsafe impl Send for WinSqliteApi {}

impl WinSqliteApi {
    fn load() -> Option<Self> {
        unsafe {
            let hmod = LoadLibraryA(s!("winsqlite3.dll")).ok()?;
            let sym = |name: PCSTR| -> Option<*const c_void> {
                GetProcAddress(hmod, name).map(|f| f as *const c_void)
            };
            Some(Self {
                _mod: hmod,
                open_v2: std::mem::transmute(sym(s!("sqlite3_open_v2"))?),
                close: std::mem::transmute(sym(s!("sqlite3_close"))?),
                busy_timeout: std::mem::transmute(sym(s!("sqlite3_busy_timeout"))?),
                prepare_v2: std::mem::transmute(sym(s!("sqlite3_prepare_v2"))?),
                bind_int64: std::mem::transmute(sym(s!("sqlite3_bind_int64"))?),
                step: std::mem::transmute(sym(s!("sqlite3_step"))?),
                column_int64: std::mem::transmute(sym(s!("sqlite3_column_int64"))?),
                column_text: std::mem::transmute(sym(s!("sqlite3_column_text"))?),
                column_blob: std::mem::transmute(sym(s!("sqlite3_column_blob"))?),
                column_bytes: std::mem::transmute(sym(s!("sqlite3_column_bytes"))?),
                finalize: std::mem::transmute(sym(s!("sqlite3_finalize"))?),
            })
        }
    }
}

pub fn sqlite_file_uri(path: &Path) -> String {
    let slash = path.to_string_lossy().replace('\\', "/");
    let mut encoded = String::with_capacity(slash.len() + 16);
    for ch in slash.chars() {
        match ch {
            '%' => encoded.push_str("%25"),
            '?' => encoded.push_str("%3F"),
            '#' => encoded.push_str("%23"),
            ' ' => encoded.push_str("%20"),
            _ => encoded.push(ch),
        }
    }
    format!("file:///{}?mode=ro&immutable=0", encoded)
}

fn wpndatabase_uri() -> Option<CString> {
    let local_app = env::var("LOCALAPPDATA").ok()?;
    let path: PathBuf = PathBuf::from(local_app)
        .join("Microsoft")
        .join("Windows")
        .join("Notifications")
        .join("wpndatabase.db");
    if !path.is_file() {
        return None;
    }
    CString::new(sqlite_file_uri(&path)).ok()
}

pub struct NotifyWatcher {
    sqlite: Option<WinSqliteApi>,
    sqlite_checked: bool,
    last_seen_id: Option<i64>,
    last_poll: Instant,
    queue: VecDeque<(NotifyEvent, Instant)>,
}

impl NotifyWatcher {
    pub fn new() -> Self {
        Self {
            sqlite: None,
            sqlite_checked: false,
            last_seen_id: None,
            last_poll: Instant::now() - Duration::from_secs(5),
            queue: VecDeque::with_capacity(8),
        }
    }

    pub fn ack_sent(&mut self, id: u64) {
        if self.queue.front().map(|(e, _)| e.id == id).unwrap_or(false) {
            self.queue.pop_front();
        }
    }

    pub fn peek_next(&mut self, cfg: &AgentConfig, is_night: bool, is_gaming: bool) -> Option<NotifyEvent> {
        if !cfg.notify_enabled {
            self.last_seen_id = None;
            self.queue.clear();
            return None;
        }
        while self
            .queue
            .front()
            .map(|(_, at)| at.elapsed() > Duration::from_secs(30))
            .unwrap_or(false)
        {
            self.queue.pop_front();
        }

        if self.last_poll.elapsed() >= Duration::from_millis(1500) {
            self.last_poll = Instant::now();
            self.poll_db(cfg, is_night, is_gaming);
        }

        self.queue.front().map(|(e, _)| e.clone())
    }

    fn poll_db(&mut self, cfg: &AgentConfig, is_night: bool, is_gaming: bool) {
        if !self.sqlite_checked {
            self.sqlite_checked = true;
            self.sqlite = WinSqliteApi::load();
        }
        let Some(ref api) = self.sqlite else { return };
        let Some(uri_c) = wpndatabase_uri() else { return };

        unsafe {
            let mut db: SqliteDb = std::ptr::null_mut();
            if (api.open_v2)(
                uri_c.as_ptr(),
                &mut db,
                SQLITE_OPEN_READONLY | SQLITE_OPEN_URI,
                std::ptr::null(),
            ) != SQLITE_OK
                || db.is_null()
            {
                if !db.is_null() {
                    (api.close)(db);
                }
                return;
            }
            (api.busy_timeout)(db, 120);

            if self.last_seen_id.is_none() {
                let sql_max = c"SELECT COALESCE(MAX(Id), 0) FROM Notification;";
                let mut stmt: SqliteStmt = std::ptr::null_mut();
                if (api.prepare_v2)(db, sql_max.as_ptr(), -1, &mut stmt, std::ptr::null_mut()) == SQLITE_OK
                    && !stmt.is_null()
                {
                    if (api.step)(stmt) == SQLITE_ROW {
                        self.last_seen_id = Some((api.column_int64)(stmt, 0));
                    }
                    (api.finalize)(stmt);
                }
                (api.close)(db);
                return;
            }

            let since = self.last_seen_id.unwrap_or(0);
            let sql_q = c"SELECT n.Id, COALESCE(h.PrimaryId, ''), n.Payload FROM Notification n LEFT JOIN NotificationHandler h ON n.HandlerId = h.RecordId WHERE n.Id > ?1 AND n.Type = 'toast' AND n.Payload IS NOT NULL ORDER BY n.Id ASC LIMIT 8;";
            let mut stmt: SqliteStmt = std::ptr::null_mut();
            if (api.prepare_v2)(db, sql_q.as_ptr(), -1, &mut stmt, std::ptr::null_mut()) == SQLITE_OK
                && !stmt.is_null()
            {
                (api.bind_int64)(stmt, 1, since);
                while (api.step)(stmt) == SQLITE_ROW {
                    let row_id = (api.column_int64)(stmt, 0);
                    if row_id > self.last_seen_id.unwrap_or(0) {
                        self.last_seen_id = Some(row_id);
                    }
                    let pid_ptr = (api.column_text)(stmt, 1);
                    let primary_id = if pid_ptr.is_null() {
                        String::new()
                    } else {
                        CStr::from_ptr(pid_ptr as *const c_char)
                            .to_string_lossy()
                            .into_owned()
                    };
                    let blob_ptr = (api.column_blob)(stmt, 2);
                    let blob_len = (api.column_bytes)(stmt, 2).max(0) as usize;
                    let xml = if blob_ptr.is_null() || blob_len == 0 {
                        String::new()
                    } else {
                        let slice = std::slice::from_raw_parts(blob_ptr as *const u8, blob_len);
                        String::from_utf8_lossy(slice).into_owned()
                    };
                    if let Some(ev) =
                        filter_and_build_notify(row_id.max(0) as u64, &primary_id, &xml, cfg, is_night, is_gaming)
                    {
                        if self.queue.len() >= 8 {
                            self.queue.pop_front();
                        }
                        self.queue.push_back((ev, Instant::now()));
                    }
                }
                (api.finalize)(stmt);
            }
            (api.close)(db);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_xml_parses_title_body_and_entities() {
        let xml = r#"<toast><visual><binding template="ToastGeneric"><text>Mario &amp; Luigi</text><text>Ci vediamo alle &lt;18:00&gt;!</text><text>Seconda riga ignorata se multi-linea</text></binding></visual></toast>"#;
        let (title, body) = parse_toast_xml(xml);
        assert_eq!(title, "Mario & Luigi");
        assert!(body.starts_with("Ci vediamo alle <18:00>!"));
    }

    #[test]
    fn truncates_title_60_body_120_and_first_line() {
        let long_title = "T".repeat(80);
        let long_body = format!("{}\nseconda riga", "B".repeat(150));
        let xml = format!(
            "<toast><visual><binding><text>{}</text><text>{}</text></binding></visual></toast>",
            long_title, long_body
        );
        let mut cfg = AgentConfig::default();
        cfg.notify_enabled = true;
        cfg.notify_allowed_apps = vec!["Discord".into()];

        let ev = filter_and_build_notify(42, "com.squirrel.Discord.Discord", &xml, &cfg, false, false)
            .expect("notify expected");
        assert_eq!(ev.app, "Discord");
        assert_eq!(ev.title.chars().count(), 60);
        assert!(ev.title.ends_with('…'));
        assert_eq!(ev.body.chars().count(), 120);
        assert!(!ev.body.contains("seconda"));
        assert_eq!(ev.kind, "message");
    }

    #[test]
    fn allowlist_app_only_night_and_gaming_filters() {
        let xml = "<toast><visual><binding><text>Alice</text><text>Ciao</text></binding></visual></toast>";
        let mut cfg = AgentConfig::default();
        cfg.notify_enabled = false;
        cfg.notify_allowed_apps = vec!["WhatsApp".into()];
        assert!(filter_and_build_notify(1, "WhatsApp", xml, &cfg, false, false).is_none());

        cfg.notify_enabled = true;
        assert!(filter_and_build_notify(2, "Discord", xml, &cfg, false, false).is_none());
        assert!(filter_and_build_notify(3, "WhatsApp", xml, &cfg, true, false).is_none());
        assert!(filter_and_build_notify(4, "WhatsApp", xml, &cfg, false, true).is_none());

        cfg.notify_app_only = true;
        let ev = filter_and_build_notify(5, "WhatsApp", xml, &cfg, false, false).unwrap();
        assert_eq!(ev.app, "WhatsApp");
        assert!(ev.title.is_empty());
        assert!(ev.body.is_empty());
    }

    #[test]
    fn classifies_call_message_and_other_kinds() {
        let call_xml = "<toast scenario=\"incomingCall\"><visual><binding><text>Alex</text><text>Chiamata in arrivo</text></binding></visual></toast>";
        assert_eq!(classify_kind("Discord", call_xml, "Alex", "Chiamata in arrivo"), "call");
        assert_eq!(classify_kind("Telegram", "<toast/>", "Hi", "There"), "message");
        assert_eq!(classify_kind("Steam", "<toast/>", "Sale", "50% off"), "other");
    }

    #[test]
    fn friendly_app_name_normalizes_aumids() {
        assert_eq!(friendly_app_name("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"), "WhatsApp");
        assert_eq!(friendly_app_name("MSTeams_8wekyb3d8bbwe!MSTeams"), "Teams");
        assert_eq!(friendly_app_name("Mozilla.Firefox_123!App"), "Firefox");
    }

    #[test]
    fn sqlite_file_uri_encodes_special_path_characters() {
        let p = Path::new(r"C:\Users\Mario Rossi#1\100%Data?test\wpndatabase.db");
        assert_eq!(
            sqlite_file_uri(p),
            "file:///C:/Users/Mario%20Rossi%231/100%25Data%3Ftest/wpndatabase.db?mode=ro&immutable=0"
        );
    }
}
