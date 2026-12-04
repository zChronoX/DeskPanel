//! Logica della sessione multimediale che non dipende da Windows (testabile ovunque):
//! pulizia di titolo e artista, e decisione su quando rileggere la copertina.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

/// Dopo un cambio brano la copertina viene riletta a ogni ciclo per questo tempo:
/// Chrome aggiorna prima il titolo e poi l'immagine.
pub const COVER_RECHECK_WINDOW: Duration = Duration::from_secs(6);
/// Fuori dalla finestra la copertina viene comunque riletta ogni tanto (cambi tardivi).
pub const COVER_SLOW_RECHECK: Duration = Duration::from_secs(3);

/// Toglie il suffisso dei canali automatici di YouTube ("Waterflame - Topic" -> "Waterflame").
pub fn clean_artist(artist: &str) -> String {
    let a = artist.trim();
    for suffix in [" - topic", " – topic", " — topic"] {
        if a.len() > suffix.len() {
            let cut = a.len() - suffix.len();
            if a.is_char_boundary(cut) && a[cut..].eq_ignore_ascii_case(suffix) {
                return a[..cut].trim_end().to_string();
            }
        }
    }
    a.to_string()
}

/// Toglie dal titolo il prefisso "Artista - " quando coincide con l'artista (maiuscole ignorate).
pub fn clean_title(title: &str, artist: &str) -> String {
    let t = title.trim();
    let a = artist.trim();
    if a.is_empty() || t.len() <= a.len() || !t.is_char_boundary(a.len()) {
        return t.to_string();
    }
    if t[..a.len()].to_lowercase() != a.to_lowercase() {
        return t.to_string();
    }
    let rest = &t[a.len()..];
    for sep in [" - ", " – ", " — "] {
        if let Some(r) = rest.strip_prefix(sep) {
            let r = r.trim();
            if !r.is_empty() {
                return r.to_string();
            }
        }
    }
    t.to_string()
}

pub fn hash_bytes(raw: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    raw.hash(&mut h);
    h.finish()
}

#[derive(Debug, PartialEq, Eq)]
pub enum CoverVerdict {
    /// Stessi byte gia' mostrati (o gia' scartati): niente da fare
    Same,
    /// Byte nuovi: vanno elaborati e mandati alla board con un nuovo art_id
    New,
}

/// Decide quando rileggere la copertina e se i byte letti sono nuovi.
///
/// - Al cambio brano la copertina mostrata NON viene cancellata subito: se il brano nuovo ha la
///   stessa copertina (stesso album) non cambia nulla; se ne ha un'altra, appena arriva viene
///   mandata con un nuovo art_id.
/// - Per COVER_RECHECK_WINDOW dopo il cambio la copertina viene riletta a ogni ciclo, poi ogni
///   COVER_SLOW_RECHECK: se Chrome aggiorna l'immagine in ritardo, la si prende comunque.
/// - Se nella finestra non arriva nessuna immagine, la copertina del brano precedente va tolta.
#[derive(Debug, Default)]
pub struct CoverTracker {
    key: String,
    changed_at: Option<Instant>,
    last_read: Option<Instant>,
    shown_hash: Option<u64>,
    bad_hash: Option<u64>,
    bytes_seen_since_change: bool,
    clear_check_pending: bool,
}

impl CoverTracker {
    /// Da chiamare a ogni ciclo con l'identita' del brano. Restituisce true se e' cambiato.
    pub fn note_track(&mut self, key: &str, now: Instant) -> bool {
        if self.key == key {
            return false;
        }
        self.key = key.to_string();
        self.changed_at = Some(now);
        self.last_read = None;
        self.bytes_seen_since_change = false;
        self.clear_check_pending = true;
        true
    }

    pub fn in_window(&self, now: Instant) -> bool {
        self.changed_at
            .map(|t| now.saturating_duration_since(t) < COVER_RECHECK_WINDOW)
            .unwrap_or(false)
    }

    /// true se in questo ciclo va letta la copertina.
    pub fn want_read(&mut self, now: Instant) -> bool {
        let due = self.in_window(now)
            || self
                .last_read
                .map(|t| now.saturating_duration_since(t) >= COVER_SLOW_RECHECK)
                .unwrap_or(true);
        if due {
            self.last_read = Some(now);
        }
        due
    }

    /// Byte della copertina letti con successo (hash di hash_bytes).
    pub fn on_bytes(&mut self, hash: u64) -> CoverVerdict {
        self.bytes_seen_since_change = true;
        if Some(hash) == self.shown_hash || Some(hash) == self.bad_hash {
            CoverVerdict::Same
        } else {
            CoverVerdict::New
        }
    }

    /// I byte nuovi sono stati elaborati e mandati: ora sono la copertina mostrata.
    pub fn on_shown(&mut self, hash: u64) {
        self.shown_hash = Some(hash);
        self.bad_hash = None;
    }

    /// I byte nuovi non sono un'immagine valida: non riprovare a elaborarli a ogni ciclo.
    pub fn on_failed(&mut self, hash: u64) {
        self.bad_hash = Some(hash);
    }

    /// true (una volta sola) se la finestra e' finita senza nessuna immagine per il brano nuovo:
    /// la copertina del brano precedente va tolta.
    pub fn take_clear(&mut self, now: Instant) -> bool {
        if !self.clear_check_pending || self.in_window(now) {
            return false;
        }
        self.clear_check_pending = false;
        if self.bytes_seen_since_change {
            return false;
        }
        self.shown_hash = None;
        true
    }

    /// La sessione multimediale e' sparita: si riparte da zero.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artist_topic() {
        assert_eq!(clean_artist("Waterflame - Topic"), "Waterflame");
        assert_eq!(clean_artist("Waterflame - TOPIC "), "Waterflame");
        assert_eq!(clean_artist("Topic"), "Topic");
        assert_eq!(clean_artist(" - Topic"), "- Topic");
        assert_eq!(clean_artist("Daft Punk"), "Daft Punk");
        assert_eq!(clean_artist("Beyoncé – Topic"), "Beyoncé");
    }

    #[test]
    fn title_prefix() {
        assert_eq!(clean_title("Don Toliver - Lose My Mind", "Don Toliver"), "Lose My Mind");
        assert_eq!(clean_title("don toliver – Lose My Mind", "Don Toliver"), "Lose My Mind");
        assert_eq!(clean_title("Lose My Mind", "Don Toliver"), "Lose My Mind");
        assert_eq!(clean_title("Don Toliver - ", "Don Toliver"), "Don Toliver -");
        assert_eq!(clean_title("Don Toliverx - A", "Don Toliver"), "Don Toliverx - A");
        assert_eq!(clean_title("Àlex - Song", "Àlex"), "Song");
        assert_eq!(clean_title("Song", ""), "Song");
        // Confine di carattere non valido: niente panico
        assert_eq!(clean_title("éé - x", "a"), "éé - x");
    }

    #[test]
    fn cover_youtube_late_update() {
        let t0 = Instant::now();
        let mut c = CoverTracker::default();
        assert!(c.note_track("chrome|A|x", t0));
        assert!(c.want_read(t0));
        assert_eq!(c.on_bytes(1), CoverVerdict::New);
        c.on_shown(1);
        // Cambio brano: per qualche ciclo Chrome restituisce ancora l'immagine vecchia
        let t1 = t0 + Duration::from_secs(60);
        assert!(c.note_track("chrome|B|x", t1));
        for i in 0..5 {
            let t = t1 + Duration::from_millis(400 * i);
            assert!(c.want_read(t));
            assert_eq!(c.on_bytes(1), CoverVerdict::Same);
            assert!(!c.take_clear(t));
        }
        // Poi arriva quella nuova
        let t2 = t1 + Duration::from_millis(2400);
        assert!(c.want_read(t2));
        assert_eq!(c.on_bytes(2), CoverVerdict::New);
        c.on_shown(2);
        assert!(!c.take_clear(t1 + Duration::from_secs(7)));
    }

    #[test]
    fn cover_same_album_no_flicker() {
        let t0 = Instant::now();
        let mut c = CoverTracker::default();
        c.note_track("spotify|A|x", t0);
        c.want_read(t0);
        assert_eq!(c.on_bytes(7), CoverVerdict::New);
        c.on_shown(7);
        let t1 = t0 + Duration::from_secs(200);
        c.note_track("spotify|B|x", t1);
        assert!(c.want_read(t1));
        assert_eq!(c.on_bytes(7), CoverVerdict::Same);
        // Fine finestra: la copertina resta (byte visti), niente cancellazione
        assert!(!c.take_clear(t1 + Duration::from_secs(7)));
    }

    #[test]
    fn cover_cleared_when_new_track_has_none() {
        let t0 = Instant::now();
        let mut c = CoverTracker::default();
        c.note_track("a", t0);
        c.want_read(t0);
        c.on_bytes(3);
        c.on_shown(3);
        let t1 = t0 + Duration::from_secs(100);
        c.note_track("b", t1);
        assert!(!c.take_clear(t1 + Duration::from_secs(2)));
        assert!(c.take_clear(t1 + Duration::from_secs(7)));
        assert!(!c.take_clear(t1 + Duration::from_secs(8)));
        // Se poi l'immagine arriva tardi, e' nuova
        assert_eq!(c.on_bytes(3), CoverVerdict::New);
    }

    #[test]
    fn cover_slow_recheck_and_bad_bytes() {
        let t0 = Instant::now();
        let mut c = CoverTracker::default();
        c.note_track("a", t0);
        assert!(c.want_read(t0));
        assert_eq!(c.on_bytes(9), CoverVerdict::New);
        c.on_failed(9);
        assert_eq!(c.on_bytes(9), CoverVerdict::Same);
        let t1 = t0 + Duration::from_secs(10);
        assert!(c.want_read(t1));
        assert!(!c.want_read(t1 + Duration::from_secs(1)));
        assert!(c.want_read(t1 + Duration::from_secs(3)));
    }
}
