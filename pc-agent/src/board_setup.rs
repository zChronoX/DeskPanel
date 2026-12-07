//! Logica di prima configurazione sicura della board (Lotto G):
//! parser delle risposte `wifi_scan_result`, `wifi_status` e `ssh_status`,
//! validazione SSID/password, generazione token CSPRNG (`BCryptGenRandom`)
//! e criterio di apertura automatica della procedura guidata via USB.

use crate::config::{BoardDiag, DiscoveredBoard};
use crate::discovery_logic::link_kind;
use crate::i18n::{tr, AppLang, TextKey};
use serde::{Deserialize, Serialize};
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct WifiScanNet {
    pub ssid: String,
    pub dbm: i32,
    pub secure: bool,
}

impl WifiScanNet {
    /// Converte la potenza del segnale in 1..=4 tacche.
    pub fn signal_bars(&self) -> u8 {
        if self.dbm >= -55 {
            4
        } else if self.dbm >= -67 {
            3
        } else if self.dbm >= -78 {
            2
        } else {
            1
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct WifiScanState {
    pub scanning: bool,
    pub state: String, // "idle", "scanning", "ok", "error", "unsupported"
    pub message: String,
    pub nets: Vec<WifiScanNet>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct WifiSetupStatus {
    pub state: String, // "idle", "connecting", "connected", "failed", "error", "unsupported"
    pub ssid: String,
    pub ip: String,
    pub reason: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SshSetupStatus {
    pub state: String, // "idle", "sending", "ok", "error", "unsupported"
    pub enabled: Option<bool>,
    pub message: String,
}

pub fn parse_wifi_scan_result(cmd: &serde_json::Value) -> Option<WifiScanState> {
    if cmd.get("cmd")?.as_str()? != "wifi_scan_result" {
        return None;
    }
    let state = cmd
        .get("state")
        .and_then(|v| v.as_str())
        .unwrap_or("ok")
        .to_string();
    let message = cmd
        .get("msg")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let mut nets = Vec::new();
    if let Some(arr) = cmd.get("nets").and_then(|v| v.as_array()) {
        for item in arr.iter().take(20) {
            let Some(ssid) = item.get("ssid").and_then(|v| v.as_str()) else {
                continue;
            };
            if ssid.is_empty() {
                continue;
            }
            let dbm = item.get("dbm").and_then(|v| v.as_i64()).unwrap_or(-85) as i32;
            let secure = item
                .get("secure")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            nets.push(WifiScanNet {
                ssid: ssid.to_string(),
                dbm,
                secure,
            });
        }
    }
    Some(WifiScanState {
        scanning: false,
        state,
        message,
        nets,
    })
}

pub fn parse_wifi_status(cmd: &serde_json::Value) -> Option<WifiSetupStatus> {
    if cmd.get("cmd")?.as_str()? != "wifi_status" {
        return None;
    }
    let state = cmd.get("state")?.as_str()?.to_string();
    if state.is_empty() {
        return None;
    }
    let ssid = cmd
        .get("ssid")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let ip = cmd
        .get("ip")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let reason = cmd
        .get("reason")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let message = cmd
        .get("msg")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    Some(WifiSetupStatus {
        state,
        ssid,
        ip,
        reason,
        message,
    })
}

pub fn parse_ssh_status(cmd: &serde_json::Value) -> Option<SshSetupStatus> {
    if cmd.get("cmd")?.as_str()? != "ssh_status" {
        return None;
    }
    let state = cmd.get("state")?.as_str()?.to_string();
    if state.is_empty() {
        return None;
    }
    let enabled = cmd.get("enabled").and_then(|v| v.as_bool());
    let message = cmd
        .get("msg")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    Some(SshSetupStatus {
        state,
        enabled,
        message,
    })
}

pub fn validate_wifi_ssid_key(ssid: &str) -> Result<(), TextKey> {
    let bytes = ssid.as_bytes();
    if bytes.is_empty() || bytes.len() > 32 {
        return Err(TextKey::ErrSsidLen);
    }
    if ssid.chars().any(|c| c.is_control() || c == '"') {
        return Err(TextKey::ErrSsidCtrl);
    }
    Ok(())
}

pub fn validate_wifi_psk_key(psk: &str) -> Result<(), TextKey> {
    let bytes = psk.as_bytes();
    if bytes.len() < 8 || bytes.len() > 63 {
        return Err(TextKey::ErrPskLen);
    }
    if !bytes.iter().all(|&b| (0x20..=0x7E).contains(&b)) {
        return Err(TextKey::ErrPskAscii);
    }
    Ok(())
}

pub fn validate_ssh_password_key(pw: &str) -> Result<(), TextKey> {
    let bytes = pw.as_bytes();
    if bytes.len() < 8 || bytes.len() > 64 {
        return Err(TextKey::ErrSshLen);
    }
    if bytes.contains(&b':') || !bytes.iter().all(|&b| (0x20..=0x7E).contains(&b)) {
        return Err(TextKey::ErrSshChars);
    }
    Ok(())
}

pub fn validate_wifi_ssid_tr(lang: AppLang, ssid: &str) -> Result<(), &'static str> {
    validate_wifi_ssid_key(ssid).map_err(|k| tr(lang, k))
}

pub fn validate_wifi_psk_tr(lang: AppLang, psk: &str) -> Result<(), &'static str> {
    validate_wifi_psk_key(psk).map_err(|k| tr(lang, k))
}

pub fn validate_ssh_password_tr(lang: AppLang, pw: &str) -> Result<(), &'static str> {
    validate_ssh_password_key(pw).map_err(|k| tr(lang, k))
}

#[cfg(test)]
pub fn validate_wifi_ssid(ssid: &str) -> Result<(), &'static str> {
    validate_wifi_ssid_tr(crate::i18n::detect_windows_ui_lang(), ssid)
}

#[cfg(test)]
pub fn validate_wifi_psk(psk: &str) -> Result<(), &'static str> {
    validate_wifi_psk_tr(crate::i18n::detect_windows_ui_lang(), psk)
}

#[cfg(test)]
pub fn validate_ssh_password(pw: &str) -> Result<(), &'static str> {
    validate_ssh_password_tr(crate::i18n::detect_windows_ui_lang(), pw)
}

/// Genera un codice di sicurezza robusto (`DP-` + 14 caratteri casuali = 17 caratteri <= 22)
/// usando il generatore crittografico di Windows (`BCryptGenRandom`).
pub fn generate_secure_token() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    let limit = (256 / ALPHABET.len()) * ALPHABET.len(); // 228: rejection sampling senza modulo bias
    let mut out = String::with_capacity(17);
    out.push_str("DP-");

    let mut buf = [0u8; 64];
    while out.len() < 17 {
        let ok = unsafe {
            BCryptGenRandom(None, &mut buf, BCRYPT_USE_SYSTEM_PREFERRED_RNG).is_ok()
        };
        if !ok {
            // Ripiego d'emergenza se BCryptGenRandom fallisse mai sul sistema
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0x9E37_79B9_7F4A_7C15);
            let mut x = nanos as u64 ^ (std::process::id() as u64).rotate_left(19);
            while out.len() < 17 {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                out.push(ALPHABET[(x as usize) % ALPHABET.len()] as char);
            }
            break;
        }
        for &b in &buf {
            if (b as usize) < limit {
                out.push(ALPHABET[(b as usize) % ALPHABET.len()] as char);
                if out.len() == 17 {
                    break;
                }
            }
        }
    }
    out
}

/// Vero quando la board e' collegata esclusivamente via cavo USB (`usb0` / `192.168.7.x`)
/// su Buildroot e non ha ancora un indirizzo IP Wi-Fi.
pub fn should_auto_open_wizard(
    connected: bool,
    active_target: &str,
    discovered: &[DiscoveredBoard],
    diag: &BoardDiag,
) -> bool {
    if !connected || !diag.valid {
        return false;
    }
    // Su OpenSTLinux o nei primissimi secondi di avvio (mentre udhcpc su wlan0 potrebbe ancora
    // completare il lease di una rete gia' configurata) non aprire da soli.
    if !diag.os.starts_with("Buildroot") || diag.uptime_s < 8 {
        return false;
    }
    if !diag.wifi_ip.trim().is_empty() {
        return false;
    }
    let active_ip = active_target.split(':').next().unwrap_or("");
    let on_usb = diag.iface == "usb0" || link_kind(active_ip) == "usb";
    if !on_usb {
        return false;
    }
    // Verifica anche che la discovery non abbia gia' visto la stessa board sulla LAN
    let has_lan_route = discovered
        .iter()
        .any(|b| b.link == "lan" || b.alt.iter().any(|a| link_kind(a.split(':').next().unwrap_or("")) == "lan"));
    !has_lan_route
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_scan_status_and_ssh_messages() {
        let scan_js = json!({
            "cmd": "wifi_scan_result",
            "state": "ok",
            "msg": "",
            "nets": [
                {"ssid": "Powerline 1", "dbm": -49, "secure": true},
                {"ssid": "Ospiti", "dbm": -74, "secure": false}
            ]
        });
        let scan = parse_wifi_scan_result(&scan_js).expect("wifi_scan_result valido");
        assert_eq!(scan.state, "ok");
        assert_eq!(scan.nets.len(), 2);
        assert_eq!(scan.nets[0].ssid, "Powerline 1");
        assert_eq!(scan.nets[0].signal_bars(), 4);
        assert!(scan.nets[0].secure);
        assert_eq!(scan.nets[1].signal_bars(), 2);
        assert!(!scan.nets[1].secure);

        let deny_scan = parse_wifi_scan_result(&json!({
            "cmd": "wifi_scan_result",
            "state": "error",
            "msg": "Autorizzazione negata",
            "nets": []
        }))
        .unwrap();
        assert_eq!(deny_scan.state, "error");
        assert!(deny_scan.nets.is_empty());

        let ws_conn = parse_wifi_status(&json!({
            "cmd": "wifi_status",
            "state": "connected",
            "ssid": "Powerline 1",
            "ip": "192.168.1.135",
            "reason": "",
            "msg": "Connesso"
        }))
        .unwrap();
        assert_eq!(ws_conn.state, "connected");
        assert_eq!(ws_conn.ip, "192.168.1.135");

        let ws_fail = parse_wifi_status(&json!({
            "cmd": "wifi_status",
            "state": "failed",
            "ssid": "Powerline 1",
            "ip": "",
            "reason": "wrong_password",
            "msg": "Password Wi-Fi errata"
        }))
        .unwrap();
        assert_eq!(ws_fail.state, "failed");
        assert_eq!(ws_fail.reason, "wrong_password");

        let ssh_ok = parse_ssh_status(&json!({
            "cmd": "ssh_status",
            "state": "ok",
            "enabled": true,
            "msg": "Accesso SSH attivato"
        }))
        .unwrap();
        assert_eq!(ssh_ok.state, "ok");
        assert_eq!(ssh_ok.enabled, Some(true));

        let ssh_unsup = parse_ssh_status(&json!({
            "cmd": "ssh_status",
            "state": "unsupported",
            "msg": "Solo Buildroot"
        }))
        .unwrap();
        assert_eq!(ssh_unsup.state, "unsupported");
        assert_eq!(ssh_unsup.enabled, None);
    }

    #[test]
    fn validation_rules_match_firmware() {
        assert!(validate_wifi_ssid("Casa 2.4GHz").is_ok());
        assert!(validate_wifi_ssid("Caffè").is_ok());
        assert!(validate_wifi_ssid("").is_err());
        assert!(validate_wifi_ssid(&"a".repeat(33)).is_err());
        assert!(validate_wifi_ssid("Bad\"Quote").is_err());
        assert!(validate_wifi_ssid("Bad\nLine").is_err());

        assert!(validate_wifi_psk("12345678").is_ok());
        assert!(validate_wifi_psk(&"x".repeat(63)).is_ok());
        assert!(validate_wifi_psk("1234567").is_err());
        assert!(validate_wifi_psk(&"x".repeat(64)).is_err());
        assert!(validate_wifi_psk("non_ascii_è_123").is_err());

        assert!(validate_ssh_password("StrongPass!99").is_ok());
        assert!(validate_ssh_password(&"y".repeat(64)).is_ok());
        assert!(validate_ssh_password("short77").is_err());
        assert!(validate_ssh_password(&"y".repeat(65)).is_err());
        assert!(validate_ssh_password("no:colons:allowed").is_err());
    }

    #[test]
    fn secure_token_meets_constraints() {
        let t1 = generate_secure_token();
        let t2 = generate_secure_token();
        assert!(t1.starts_with("DP-"));
        assert_eq!(t1.len(), 17); // 14 caratteri casuali (>= 12) e totale <= 22
        assert!(t1.len() <= 22);
        assert!(t1[3..].len() >= 12);
        assert!(t1.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
        assert_ne!(t1, t2);
    }

    #[test]
    fn wizard_auto_open_only_usb_without_wifi() {
        let usb_disc = vec![DiscoveredBoard {
            ip: "192.168.7.1".into(),
            port: 7777,
            host: "stm32mp1-deskpanel".into(),
            link: "usb".into(),
            alt: vec![],
        }];
        let mut diag = BoardDiag {
            valid: true,
            os: "Buildroot 6.6.116".into(),
            uptime_s: 25,
            ip: "192.168.7.1".into(),
            iface: "usb0".into(),
            wifi_ip: String::new(),
            ..Default::default()
        };
        assert!(should_auto_open_wizard(true, "192.168.7.1:7777", &usb_disc, &diag));

        // Con IP Wi-Fi gia' assegnato non deve aprirsi da sola
        diag.wifi_ip = "192.168.1.135".into();
        assert!(!should_auto_open_wizard(true, "192.168.7.1:7777", &usb_disc, &diag));

        // Su OpenSTLinux non deve aprirsi da sola
        diag.wifi_ip.clear();
        diag.os = "OpenSTLinux 6.18".into();
        assert!(!should_auto_open_wizard(true, "192.168.7.1:7777", &usb_disc, &diag));
    }
}
