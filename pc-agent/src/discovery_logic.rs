//! Raggruppamento delle risposte della ricerca automatica (senza dipendenze Windows).
//!
//! La stessa board puo' rispondere da piu' strade (Wi-Fi e rete USB su CN7): nella lista
//! deve comparire una volta sola, con la strada principale e quelle di riserva.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct DiscoveredBoard {
    /// Strada principale (la prima da provare)
    pub ip: String,
    pub port: u16,
    pub host: String,
    /// Tipo di collegamento della strada principale: "lan", "usb" o "local" (simulatore)
    #[serde(default)]
    pub link: String,
    /// Strade di riserva "ip:porta", nell'ordine in cui provarle
    #[serde(default)]
    pub alt: Vec<String>,
}

impl DiscoveredBoard {
    pub fn addr(&self) -> String {
        format!("{}:{}", self.ip, self.port)
    }

    /// Tutte le strade, principale per prima
    pub fn all_addrs(&self) -> Vec<String> {
        let mut v = vec![self.addr()];
        v.extend(self.alt.iter().cloned());
        v
    }
}

/// Classifica un indirizzo: la rete USB dell'immagine ST usa 192.168.7.0/24.
pub fn link_kind(ip: &str) -> &'static str {
    if ip.starts_with("127.") {
        "local"
    } else if ip.starts_with("192.168.7.") {
        "usb"
    } else {
        "lan"
    }
}

fn link_rank(kind: &str) -> u8 {
    match kind {
        "lan" => 0,
        "usb" => 1,
        _ => 2,
    }
}

/// Etichetta leggibile del collegamento
#[allow(dead_code)]
pub fn link_label(kind: &str) -> &'static str {
    match kind {
        "usb" => "USB",
        "local" => "Simulatore",
        _ => "Wi-Fi / LAN",
    }
}

/// Raggruppa per nome host le risposte (ip, porta, host), una voce per board.
/// Ordine: board vere prima del simulatore sullo stesso PC; dentro ogni board LAN, poi USB, poi locale.
pub fn group_boards(raw: &[(String, u16, String)], my_host: &str) -> Vec<DiscoveredBoard> {
    let mut groups: Vec<(String, Vec<(String, u16)>)> = Vec::new();
    for (ip, port, host) in raw {
        let key = host.trim().to_ascii_lowercase();
        let entry = match groups.iter_mut().find(|(k, _)| *k == key) {
            Some(e) => e,
            None => {
                groups.push((key, Vec::new()));
                groups.last_mut().unwrap()
            }
        };
        if !entry.1.iter().any(|(i, p)| i == ip && p == port) {
            entry.1.push((ip.clone(), *port));
        }
    }

    let mut out: Vec<DiscoveredBoard> = groups
        .into_iter()
        .filter_map(|(_, mut paths)| {
            paths.sort_by_key(|(ip, _)| link_rank(link_kind(ip)));
            let (ip, port) = paths.first()?.clone();
            let host = raw
                .iter()
                .find(|(i, p, _)| *i == ip && *p == port)
                .map(|(_, _, h)| h.clone())
                .unwrap_or_default();
            Some(DiscoveredBoard {
                link: link_kind(&ip).to_string(),
                alt: paths.iter().skip(1).map(|(i, p)| format!("{}:{}", i, p)).collect(),
                ip,
                port,
                host,
            })
        })
        .collect();

    out.sort_by_key(|b| {
        (
            b.link == "local",
            !my_host.is_empty() && b.host.eq_ignore_ascii_case(my_host),
        )
    });
    out
}

/// Collegamento in uso, dal nome dell'interfaccia che la board riporta in `board_diag`
/// (`wlan0`, `eth0`, `usb0`); se manca, dall'indirizzo IP.
#[allow(dead_code)]
pub fn active_link_label(iface: &str, ip: &str) -> &'static str {
    if iface.starts_with("usb") || (iface.is_empty() && link_kind(ip) == "usb") {
        "USB"
    } else if iface.starts_with("eth") || iface.starts_with("end") {
        "Ethernet"
    } else {
        "Wi-Fi"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(ip: &str, host: &str) -> (String, u16, String) {
        (ip.to_string(), 7777, host.to_string())
    }

    #[test]
    fn same_board_wifi_and_usb() {
        let raw = vec![
            r("192.168.7.1", "stm32mp1-42-83-91"),
            r("192.168.1.135", "stm32mp1-42-83-91"),
            r("127.0.0.1", "DESKTOP-PC"),
        ];
        let g = group_boards(&raw, "DESKTOP-PC");
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].ip, "192.168.1.135");
        assert_eq!(g[0].link, "lan");
        assert_eq!(g[0].alt, vec!["192.168.7.1:7777".to_string()]);
        assert_eq!(g[0].all_addrs().len(), 2);
        assert_eq!(g[1].link, "local");
    }

    #[test]
    fn usb_only_and_duplicates() {
        let raw = vec![r("192.168.7.1", "B"), r("192.168.7.1", "B")];
        let g = group_boards(&raw, "PC");
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].link, "usb");
        assert!(g[0].alt.is_empty());
    }

    #[test]
    fn active_link_from_board_iface() {
        assert_eq!(active_link_label("eth0", "192.168.1.135"), "Ethernet");
        assert_eq!(active_link_label("wlan0", "192.168.1.135"), "Wi-Fi");
        assert_eq!(active_link_label("usb0", "192.168.7.1"), "USB");
        assert_eq!(active_link_label("", "192.168.7.1"), "USB");
        assert_eq!(active_link_label("", "192.168.1.135"), "Wi-Fi");
    }

    #[test]
    fn old_snapshot_without_new_fields() {
        let b: DiscoveredBoard =
            serde_json::from_str(r#"{"ip":"1.2.3.4","port":7777,"host":"x"}"#).unwrap();
        assert!(b.alt.is_empty());
        assert_eq!(b.link, "");
    }
}
