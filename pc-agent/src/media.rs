use base64::Engine;
use crate::supervise::{spawn_supervised, LockExt};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::RgbImage;
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager as SM,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PBStatus,
};
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

use crate::media_meta::{clean_artist, clean_title, hash_bytes, CoverTracker, CoverVerdict};

const COVER_SIZE: u32 = 188;
const FILETIME_UNIX_DIFF_100NS: i64 = 116_444_736_000_000_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MediaMetrics {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub pos_s: i32,
    pub dur_s: i32,
    pub art_id: i32,
    pub art_rgb: Option<[u8; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub art_b64: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vol_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vol_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vol: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mute: Option<bool>,
}

struct SharedMediaState {
    latest: Option<MediaMetrics>,
    cover: CoverTracker,
    art_id: i32,
    art_b64: Option<String>,
    art_rgb: Option<[u8; 3]>,
    sent_art_id: i32,
}

enum MediaCmd {
    Action(String),
    Seek(i64),
}

pub struct MediaWatcher {
    state: Arc<Mutex<SharedMediaState>>,
    tx: Sender<MediaCmd>,
}

fn clean_app_name(app_id: &str) -> String {
    let low = app_id.to_ascii_lowercase();
    if low.contains("spotify") {
        return "Spotify".into();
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
    if low.contains("brave") {
        return "Brave".into();
    }
    if low.contains("opera") {
        return "Opera".into();
    }
    if low.contains("music") {
        return "Music".into();
    }
    let base = app_id
        .split('!')
        .next()
        .unwrap_or(app_id)
        .rsplit('\\')
        .next()
        .unwrap_or(app_id);
    let stem = base.strip_suffix(".exe").or_else(|| base.strip_suffix(".EXE")).unwrap_or(base);
    stem.chars().take(24).collect()
}

fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d <= 1e-4 {
        0.0
    } else if (max - r).abs() < 1e-5 {
        (((g - b) / d) + 6.0) % 6.0 / 6.0
    } else if (max - g).abs() < 1e-5 {
        (((b - r) / d) + 2.0) / 6.0
    } else {
        (((r - g) / d) + 4.0) / 6.0
    };
    let s = if max <= 1e-4 { 0.0 } else { d / max };
    (h, s, max)
}

fn dominant_rgb(sq: &RgbImage) -> [u8; 3] {
    let small = image::imageops::resize(sq, 24, 24, FilterType::Triangle);
    let mut bins = [[0.0f32; 4]; 12];
    let (mut mr, mut mg, mut mb, mut mn) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);

    for p in small.pixels() {
        let (r, g, b) = (p[0] as f32, p[1] as f32, p[2] as f32);
        let (h, s, v) = rgb_to_hsv(r / 255.0, g / 255.0, b / 255.0);
        if v < 0.12 || (v > 0.95 && s < 0.15) {
            continue;
        }
        mr += r;
        mg += g;
        mb += b;
        mn += 1.0;
        if s >= 0.16 {
            let idx = ((h * 12.0) as usize) % 12;
            let w = s.powf(1.3) * (0.35 + 0.65 * v);
            bins[idx][0] += w;
            bins[idx][1] += r * w;
            bins[idx][2] += g * w;
            bins[idx][3] += b * w;
        }
    }

    if let Some(best) = bins.iter().max_by(|a, b| a[0].total_cmp(&b[0])) {
        if best[0] > 0.5 {
            let w = best[0];
            return [
                (best[1] / w).round() as u8,
                (best[2] / w).round() as u8,
                (best[3] / w).round() as u8,
            ];
        }
    }
    if mn > 0.0 {
        return [
            (mr / mn).round() as u8,
            (mg / mn).round() as u8,
            (mb / mn).round() as u8,
        ];
    }
    [96, 132, 176]
}

fn process_cover_bytes(raw: &[u8]) -> Option<(String, [u8; 3])> {
    let dyn_img = image::load_from_memory(raw).ok()?;
    let mut rgb_img = dyn_img.to_rgb8();
    let (mut w, mut h) = rgb_img.dimensions();
    if w < 16 || h < 16 {
        return None;
    }

    // Rimuove bande nere sopra/sotto delle miniature 16:9 di YouTube
    if (w as f32) > (h as f32) * 1.15 && h >= 64 {
        let step_x = (w / 16).max(1);
        let max_trim = h / 4;
        let mut top = 0;
        while top < max_trim {
            let bright = (0..w)
                .step_by(step_x as usize)
                .map(|x| {
                    let p = rgb_img.get_pixel(x, top);
                    p[0].max(p[1]).max(p[2])
                })
                .max()
                .unwrap_or(0);
            if bright > 18 {
                break;
            }
            top += 1;
        }
        let mut bot = h - 1;
        while (h - 1 - bot) < max_trim && bot > top + 32 {
            let bright = (0..w)
                .step_by(step_x as usize)
                .map(|x| {
                    let p = rgb_img.get_pixel(x, bot);
                    p[0].max(p[1]).max(p[2])
                })
                .max()
                .unwrap_or(0);
            if bright > 18 {
                break;
            }
            bot -= 1;
        }
        if top > 2 || bot + 3 < h {
            rgb_img = image::imageops::crop_imm(&rgb_img, 0, top, w, bot - top + 1).to_image();
            (w, h) = rgb_img.dimensions();
        }
    }

    let side = w.min(h);
    let left = (w - side) / 2;
    let top = (h - side) / 2;
    let sq = image::imageops::crop_imm(&rgb_img, left, top, side, side).to_image();
    let dom = dominant_rgb(&sq);
    let small_src = side < 200;
    let resized = if small_src {
        // Miniature YouTube piccole (< 200 px): ingrandimento morbido per evitare blocchetti
        let up = image::imageops::resize(&sq, COVER_SIZE, COVER_SIZE, FilterType::CatmullRom);
        image::imageops::blur(&up, 0.5)
    } else {
        image::imageops::resize(&sq, COVER_SIZE, COVER_SIZE, FilterType::Lanczos3)
    };

    let mut jpg_bytes = Vec::new();
    let quals: [u8; 3] = if small_src { [84, 76, 70] } else { [82, 75, 70] };
    for qual in quals {
        jpg_bytes.clear();
        let mut cur = Cursor::new(&mut jpg_bytes);
        let mut enc = JpegEncoder::new_with_quality(&mut cur, qual);
        if enc.encode_image(&resized).is_ok() && (jpg_bytes.len() <= 24_000 || qual == 70) {
            break;
        }
    }
    if jpg_bytes.len() > 30_000 {
        jpg_bytes.clear();
        let mut cur = Cursor::new(&mut jpg_bytes);
        let mut enc = JpegEncoder::new_with_quality(&mut cur, 60);
        let _ = enc.encode_image(&resized);
    }
    if jpg_bytes.is_empty() {
        return None;
    }

    let b64 = base64::engine::general_purpose::STANDARD.encode(&jpg_bytes);
    Some((b64, dom))
}

fn read_thumb_bytes(thumb_ref: &IRandomAccessStreamReference) -> Option<Vec<u8>> {
    let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 10 * 1024 * 1024 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let loaded = reader.LoadAsync(size as u32).ok()?.get().ok()?;
    if loaded == 0 {
        return None;
    }
    let mut buf = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut buf).ok()?;
    let _ = reader.Close();
    let _ = stream.Close();
    Some(buf)
}

fn pick_session(mgr: &SM) -> Option<GlobalSystemMediaTransportControlsSession> {
    if let Ok(sessions) = mgr.GetSessions() {
        let count = sessions.Size().unwrap_or(0);
        let mut first = None;
        for i in 0..count {
            if let Ok(s) = sessions.GetAt(i) {
                if first.is_none() {
                    first = Some(s.clone());
                }
                if let Ok(pb) = s.GetPlaybackInfo() {
                    if pb.PlaybackStatus().ok() == Some(PBStatus::Playing) {
                        return Some(s);
                    }
                }
            }
        }
        if let Ok(cur) = mgr.GetCurrentSession() {
            return Some(cur);
        }
        return first;
    }
    mgr.GetCurrentSession().ok()
}

impl MediaWatcher {
    pub fn new() -> Self {
        let state = Arc::new(Mutex::new(SharedMediaState {
            latest: None,
            cover: CoverTracker::default(),
            art_id: 0,
            art_b64: None,
            art_rgb: None,
            sent_art_id: -1,
        }));
        let st_clone = Arc::clone(&state);
        let (tx, rx) = mpsc::channel();
        spawn_supervised("media", move || Self::worker_loop(&st_clone, &rx));
        Self { state, tx }
    }

    pub fn request_art_resend(&self) {
        self.state.lock_ok().sent_art_id = -1;
    }

    pub fn ack_art_sent(&self, art_id: i32) {
        if art_id > 0 {
            let mut st = self.state.lock_ok();
            if st.sent_art_id < art_id {
                st.sent_art_id = art_id;
            }
        }
    }

    pub fn get(&self, include_unsent_art: bool) -> Option<MediaMetrics> {
        let st = self.state.lock_ok();
        let mut m = st.latest.clone()?;
        if include_unsent_art && st.art_id > 0 && st.sent_art_id != st.art_id {
            m.art_b64 = st.art_b64.clone();
        }
        Some(m)
    }

    pub fn send_action(&self, action: &str) {
        let _ = self.tx.send(MediaCmd::Action(action.to_string()));
    }

    pub fn send_seek(&self, pos_s: i64) {
        let clamped = pos_s.max(0);
        let _ = self.tx.send(MediaCmd::Seek(clamped));
    }

    fn apply_cmd(mgr: &SM, cmd: MediaCmd) {
        if let Some(sess) = pick_session(mgr) {
            match cmd {
                MediaCmd::Action(act) => match act.as_str() {
                    "play_pause" => { let _ = sess.TryTogglePlayPauseAsync().and_then(|o| o.get()); }
                    "next" => { let _ = sess.TrySkipNextAsync().and_then(|o| o.get()); }
                    "prev" => { let _ = sess.TrySkipPreviousAsync().and_then(|o| o.get()); }
                    _ => {}
                },
                MediaCmd::Seek(pos_s) => {
                    let pos_100ns = pos_s.saturating_mul(10_000_000);
                    let _ = sess.TryChangePlaybackPositionAsync(pos_100ns).and_then(|o| o.get());
                }
            }
        }
    }

    fn worker_loop(state: &Arc<Mutex<SharedMediaState>>, rx: &Receiver<MediaCmd>) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }

        let Ok(mgr_op) = SM::RequestAsync() else { return };
        let Ok(mgr) = mgr_op.get() else { return };

        loop {
            while let Ok(cmd) = rx.try_recv() {
                Self::apply_cmd(&mgr, cmd);
            }

            let polled = Self::poll_once(&mgr, state);
            {
                let mut st = state.lock_ok();
                if polled.is_none() {
                    st.cover.reset();
                    st.art_b64 = None;
                    st.art_rgb = None;
                }
                st.latest = polled;
            }

            if let Ok(cmd) = rx.recv_timeout(Duration::from_millis(400)) {
                Self::apply_cmd(&mgr, cmd);
            }
        }
    }

    fn poll_once(mgr: &SM, state: &Arc<Mutex<SharedMediaState>>) -> Option<MediaMetrics> {
        let sess = pick_session(mgr)?;
        let props = sess.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
        let raw_title = props.Title().map(|s| s.to_string_lossy()).unwrap_or_default();
        let raw_artist = props.Artist().map(|s| s.to_string_lossy()).unwrap_or_default();
        // Pulizia metadati di YouTube: "Artista - Topic" e titolo con l'artista ripetuto
        let artist_full = clean_artist(&raw_artist);
        let title_full = clean_title(&raw_title, &artist_full);
        let title: String = title_full.chars().take(80).collect();
        let artist: String = artist_full.chars().take(64).collect();
        if title.is_empty() && artist.is_empty() {
            return None;
        }

        let app_raw = sess.SourceAppUserModelId().map(|s| s.to_string_lossy()).unwrap_or_default();
        let app = clean_app_name(&app_raw);
        let new_key = format!("{}|{}|{}", app, title, artist);

        // Copertina: dopo un cambio brano si rilegge a ogni ciclo per qualche secondo (Chrome
        // aggiorna l'immagine dopo il titolo), poi ogni pochi secondi; si rielabora solo se i byte cambiano.
        let now = Instant::now();
        let want_read = {
            let mut st = state.lock_ok();
            st.cover.note_track(&new_key, now);
            st.cover.want_read(now)
        };

        if want_read {
            if let Some(raw) = props.Thumbnail().ok().and_then(|r| read_thumb_bytes(&r)) {
                let h = hash_bytes(&raw);
                let verdict = state.lock_ok().cover.on_bytes(h);
                if verdict == CoverVerdict::New {
                    let processed = process_cover_bytes(&raw);
                    let mut st = state.lock_ok();
                    match processed {
                        Some((b64, rgb)) => {
                            st.art_id += 1;
                            st.art_b64 = Some(b64);
                            st.art_rgb = Some(rgb);
                            st.cover.on_shown(h);
                        }
                        None => st.cover.on_failed(h),
                    }
                }
            }
        }

        {
            let mut st = state.lock_ok();
            if st.cover.take_clear(now) {
                // Il brano nuovo non ha copertina: non lasciare quella del brano precedente
                st.art_b64 = None;
                st.art_rgb = None;
            }
        }

        let playing = sess
            .GetPlaybackInfo()
            .ok()
            .and_then(|pb| pb.PlaybackStatus().ok())
            .map(|st| st == PBStatus::Playing)
            .unwrap_or(false);

        let mut pos_s = 0.0f64;
        let mut dur_s = 0.0f64;
        if let Ok(tl) = sess.GetTimelineProperties() {
            if let Ok(end) = tl.EndTime() {
                dur_s = (end.Duration as f64 / 10_000_000.0).max(0.0);
            }
            if let Ok(pos) = tl.Position() {
                pos_s = (pos.Duration as f64 / 10_000_000.0).max(0.0);
            }
            if playing && dur_s > 0.0 {
                if let Ok(lu) = tl.LastUpdatedTime() {
                    if lu.UniversalTime > FILETIME_UNIX_DIFF_100NS {
                        let lu_unix = (lu.UniversalTime - FILETIME_UNIX_DIFF_100NS) as f64 / 10_000_000.0;
                        let now_unix = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .map(|d| d.as_secs_f64())
                            .unwrap_or(lu_unix);
                        let elapsed = now_unix - lu_unix;
                        if (0.0..=(dur_s + 5.0)).contains(&elapsed) {
                            pos_s = (pos_s + elapsed).min(dur_s);
                        }
                    }
                }
            }
        }

        let (art_id, art_rgb) = {
            let st = state.lock_ok();
            let aid = if st.art_b64.is_some() { st.art_id } else { 0 };
            (aid, st.art_rgb)
        };

        Some(MediaMetrics {
            app,
            title,
            artist,
            playing,
            pos_s: pos_s.round() as i32,
            dur_s: dur_s.round() as i32,
            art_id,
            art_rgb,
            art_b64: None,
            vol_id: None,
            vol_name: None,
            vol: None,
            mute: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_png(w: u32, h: u32) -> Vec<u8> {
        let mut img = RgbImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                img.put_pixel(
                    x,
                    y,
                    image::Rgb([((x * 7) % 255) as u8, ((y * 11) % 255) as u8, 140]),
                );
            }
        }
        let mut out = Vec::new();
        let mut cur = Cursor::new(&mut out);
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut cur, image::ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn small_and_large_covers_encode_within_budget() {
        for (w, h) in [(120, 90), (600, 600)] {
            let png = make_test_png(w, h);
            let (b64, _rgb) = process_cover_bytes(&png).unwrap();
            let jpg = base64::engine::general_purpose::STANDARD.decode(&b64).unwrap();
            assert!(jpg.starts_with(&[0xFF, 0xD8]));
            assert!(jpg.len() < 32768, "jpeg troppo grande: {}", jpg.len());
        }
    }
}
