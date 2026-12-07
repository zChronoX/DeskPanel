//! Controllo aggiornamenti da GitHub Releases (`zChronoX/DeskPanel`)
//! con confronto semantico delle versioni, verifica SHA-256 sul campo `digest`
//! dell'asset `DeskPanel_Setup.exe` e avvio installer solo su consenso dell'utente.

use crate::fw_ota::sha256_hex;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::core::{w, PCWSTR};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub const GITHUB_RELEASES_LATEST_URL: &str =
    "https://api.github.com/repos/zChronoX/DeskPanel/releases/latest";
pub const GITHUB_RELEASES_PAGE_URL: &str =
    "https://github.com/zChronoX/DeskPanel/releases/latest";
pub const INSTALLER_ASSET_NAME: &str = "DeskPanel_Setup.exe";
const MAX_INSTALLER_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

/// Parsa una versione semantica (`v1.3.0` o `1.3.0`), ignorando eventuali suffissi `+build`
/// e rifiutando le pre-release (`-alpha`, `-rc1`, ecc.).
pub fn parse_semver(raw: &str) -> Option<SemVer> {
    let trimmed = raw.trim();
    let no_v = trimmed.strip_prefix('v').or_else(|| trimmed.strip_prefix('V')).unwrap_or(trimmed);
    let no_build = no_v.split('+').next().unwrap_or("");
    if no_build.is_empty() || no_build.contains('-') {
        return None;
    }
    let mut parts = no_build.split('.');
    let major: u64 = parts.next()?.parse().ok()?;
    let minor: u64 = parts.next()?.parse().ok()?;
    let patch: u64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(SemVer {
        major,
        minor,
        patch,
    })
}

pub fn is_newer_version(remote_tag: &str, current_version: &str) -> bool {
    match (parse_semver(remote_tag), parse_semver(current_version)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

pub fn parse_sha256_digest(raw: &str) -> Option<String> {
    let t = raw.trim();
    let hex_part = t
        .strip_prefix("sha256:")
        .or_else(|| t.strip_prefix("SHA256:"))
        .unwrap_or(t)
        .trim();
    if hex_part.len() == 64 && hex_part.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(hex_part.to_ascii_lowercase())
    } else {
        None
    }
}

pub fn verify_sha256_bytes(bytes: &[u8], expected_hex: &str) -> bool {
    let Some(norm) = parse_sha256_digest(expected_hex) else {
        return false;
    };
    sha256_hex(bytes) == norm
}

pub fn shorten_release_notes(raw: &str, max_chars: usize) -> String {
    let mut out_lines: Vec<String> = Vec::new();
    for line in raw.lines() {
        let mut s = line.trim();
        if s.is_empty() || s.starts_with("![") || s.starts_with("<img") || s == "---" {
            continue;
        }
        s = s.trim_start_matches('#').trim();
        if s.is_empty() {
            continue;
        }
        let cleaned = s.replace("**", "").replace('`', "");
        if !cleaned.is_empty() {
            out_lines.push(cleaned);
        }
        if out_lines.len() >= 6 {
            break;
        }
    }
    let joined = out_lines.join("\n");
    let count = joined.chars().count();
    if count <= max_chars {
        joined
    } else {
        let mut cut: String = joined.chars().take(max_chars.saturating_sub(1)).collect();
        while cut.ends_with(char::is_whitespace) {
            cut.pop();
        }
        cut.push('…');
        cut
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub html_url: String,
    pub notes: String,
    pub asset_url: Option<String>,
    pub asset_sha256: Option<String>,
}

pub fn parse_github_release(val: &serde_json::Value) -> Option<ReleaseInfo> {
    if val.get("draft").and_then(|v| v.as_bool()) == Some(true) {
        return None;
    }
    if val.get("prerelease").and_then(|v| v.as_bool()) == Some(true) {
        return None;
    }

    let tag = val.get("tag_name").and_then(|v| v.as_str())?;
    let sv = parse_semver(tag)?;
    let version = format!("{}.{}.{}", sv.major, sv.minor, sv.patch);

    let html_raw = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or(GITHUB_RELEASES_PAGE_URL);
    let html_url = if html_raw.starts_with("https://github.com/") {
        html_raw.to_string()
    } else {
        GITHUB_RELEASES_PAGE_URL.to_string()
    };

    let body = val.get("body").and_then(|v| v.as_str()).unwrap_or("");
    let notes = shorten_release_notes(body, 360);

    let mut asset_url: Option<String> = None;
    let mut asset_sha256: Option<String> = None;
    if let Some(assets) = val.get("assets").and_then(|v| v.as_array()) {
        for a in assets {
            if a.get("name").and_then(|v| v.as_str()) == Some(INSTALLER_ASSET_NAME) {
                if let Some(url) = a.get("browser_download_url").and_then(|v| v.as_str()) {
                    if url.starts_with("https://") {
                        asset_url = Some(url.to_string());
                    }
                }
                if let Some(dig) = a.get("digest").and_then(|v| v.as_str()) {
                    asset_sha256 = parse_sha256_digest(dig);
                }
                break;
            }
        }
    }

    Some(ReleaseInfo {
        version,
        html_url,
        notes,
        asset_url,
        asset_sha256,
    })
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppUpdateStatus {
    pub state: String, // "idle", "checking", "up_to_date", "available", "downloading", "installing", "error"
    pub latest_version: String,
    pub html_url: String,
    pub notes: String,
    pub can_auto_install: bool,
    pub asset_url: String,
    pub asset_sha256: String,
    pub error_code: String,
    pub last_check_ts: u64,
}

fn now_unix_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn check_latest_release(current_version: &str) -> AppUpdateStatus {
    let ts = now_unix_s();
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(12))
        .build();

    let ua = format!("DeskPanelMP157/{}", current_version);
    let resp = agent
        .get(GITHUB_RELEASES_LATEST_URL)
        .set("User-Agent", &ua)
        .set("Accept", "application/vnd.github+json")
        .call();

    match resp {
        Ok(r) => match r.into_json::<serde_json::Value>() {
            Ok(val) => {
                if let Some(rel) = parse_github_release(&val) {
                    if is_newer_version(&rel.version, current_version) {
                        let can_auto = rel.asset_url.is_some() && rel.asset_sha256.is_some();
                        return AppUpdateStatus {
                            state: "available".into(),
                            latest_version: rel.version,
                            html_url: rel.html_url,
                            notes: rel.notes,
                            can_auto_install: can_auto,
                            asset_url: rel.asset_url.unwrap_or_default(),
                            asset_sha256: rel.asset_sha256.unwrap_or_default(),
                            error_code: String::new(),
                            last_check_ts: ts,
                        };
                    }
                }
                AppUpdateStatus {
                    state: "up_to_date".into(),
                    last_check_ts: ts,
                    ..Default::default()
                }
            }
            Err(_) => AppUpdateStatus {
                state: "error".into(),
                error_code: "network".into(),
                last_check_ts: ts,
                ..Default::default()
            },
        },
        Err(ureq::Error::Status(403 | 429, _)) => AppUpdateStatus {
            state: "error".into(),
            error_code: "rate_limited".into(),
            last_check_ts: ts,
            ..Default::default()
        },
        Err(_) => AppUpdateStatus {
            state: "error".into(),
            error_code: "network".into(),
            last_check_ts: ts,
            ..Default::default()
        },
    }
}

fn update_download_dir() -> PathBuf {
    env::temp_dir().join("DeskPanelMP157").join("update")
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn download_and_launch_installer(status: &AppUpdateStatus) -> Result<(), &'static str> {
    if !status.can_auto_install
        || status.asset_url.is_empty()
        || parse_sha256_digest(&status.asset_sha256).is_none()
    {
        return Err("digest_missing");
    }

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(60))
        .build();
    let ua = format!("DeskPanelMP157/{}", env!("CARGO_PKG_VERSION"));
    let resp = agent
        .get(&status.asset_url)
        .set("User-Agent", &ua)
        .call()
        .map_err(|_| "download_failed")?;

    let mut bytes = Vec::new();
    resp.into_reader()
        .take(MAX_INSTALLER_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|_| "download_failed")?;
    if bytes.is_empty() {
        return Err("download_failed");
    }

    if !verify_sha256_bytes(&bytes, &status.asset_sha256) {
        return Err("digest_mismatch");
    }

    let dir = update_download_dir();
    fs::create_dir_all(&dir).map_err(|_| "download_failed")?;
    let part_path = dir.join("DeskPanel_Setup.exe.part");
    let final_path = dir.join(INSTALLER_ASSET_NAME);
    fs::write(&part_path, &bytes).map_err(|_| "download_failed")?;
    let _ = fs::remove_file(&final_path);
    fs::rename(&part_path, &final_path).map_err(|_| "download_failed")?;

    let exe_w = to_wide(&final_path.to_string_lossy());
    let params_w = to_wide("/SILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS");
    let dir_w = to_wide(&dir.to_string_lossy());
    let h = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(exe_w.as_ptr()),
            PCWSTR(params_w.as_ptr()),
            PCWSTR(dir_w.as_ptr()),
            SW_SHOWNORMAL,
        )
    };
    if (h.0 as isize) <= 32 {
        return Err("launch_failed");
    }
    Ok(())
}

pub fn open_url_in_browser(url: &str) {
    let target = if url.starts_with("https://github.com/") {
        url
    } else {
        GITHUB_RELEASES_PAGE_URL
    };
    let url_w = to_wide(target);
    unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(url_w.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn semver_comparison_handles_multi_digit_and_prerelease() {
        assert!(is_newer_version("1.10.0", "1.9.2"));
        assert!(is_newer_version("v1.3.0", "1.2.1"));
        assert!(!is_newer_version("1.2.1", "1.2.1"));
        assert!(!is_newer_version("1.2.0", "1.2.1"));
        assert!(!is_newer_version("v1.4.0-rc1", "1.3.0"));
        assert_eq!(
            parse_semver("v1.10.2"),
            Some(SemVer {
                major: 1,
                minor: 10,
                patch: 2
            })
        );
    }

    #[test]
    fn parse_github_release_with_digest() {
        let payload = json!({
            "tag_name": "v1.3.0",
            "draft": false,
            "prerelease": false,
            "html_url": "https://github.com/zChronoX/DeskPanel/releases/tag/v1.3.0",
            "body": "## Novità\n- **Aggiornamenti** automatici da GitHub\n- App in inglese",
            "assets": [
                {
                    "name": "DeskPanel-MP157-Buildroot-v1.3.0.zip",
                    "browser_download_url": "https://github.com/zChronoX/DeskPanel/releases/download/v1.3.0/Buildroot.zip"
                },
                {
                    "name": "DeskPanel_Setup.exe",
                    "browser_download_url": "https://github.com/zChronoX/DeskPanel/releases/download/v1.3.0/DeskPanel_Setup.exe",
                    "digest": "sha256:BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
                }
            ]
        });

        let rel = parse_github_release(&payload).expect("release valida");
        assert_eq!(rel.version, "1.3.0");
        assert_eq!(
            rel.asset_sha256.as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert!(rel.asset_url.is_some());
        assert!(rel.notes.contains("Novità"));
        assert!(!rel.notes.contains("**"));
    }

    #[test]
    fn parse_github_release_without_digest_disables_auto_install() {
        let payload = json!({
            "tag_name": "v1.3.0",
            "draft": false,
            "prerelease": false,
            "html_url": "https://github.com/zChronoX/DeskPanel/releases/tag/v1.3.0",
            "body": "Release notes",
            "assets": [
                {
                    "name": "DeskPanel_Setup.exe",
                    "browser_download_url": "https://github.com/zChronoX/DeskPanel/releases/download/v1.3.0/DeskPanel_Setup.exe"
                }
            ]
        });

        let rel = parse_github_release(&payload).expect("release valida");
        assert!(rel.asset_url.is_some());
        assert!(rel.asset_sha256.is_none());
    }

    #[test]
    fn parse_github_release_prerelease_ignored() {
        let payload = json!({
            "tag_name": "v1.4.0-rc1",
            "draft": false,
            "prerelease": true,
            "html_url": "https://github.com/zChronoX/DeskPanel/releases/tag/v1.4.0-rc1",
            "body": "Beta",
            "assets": []
        });
        assert!(parse_github_release(&payload).is_none());
    }

    #[test]
    fn sha256_verification_accepts_match_and_rejects_tamper() {
        let expected = "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(verify_sha256_bytes(b"abc", expected));
        assert!(!verify_sha256_bytes(b"abd", expected));
        assert!(!verify_sha256_bytes(b"abc", "sha256:not-valid-hex"));
    }
}
