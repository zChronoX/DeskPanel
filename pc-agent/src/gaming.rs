use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::Path;
use std::time::{Duration, Instant};

use windows::core::{s, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Memory::{
    MapViewOfFile, OpenFileMappingA, UnmapViewOfFile, FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GamingMetrics {
    pub active: bool,
    pub rtss: bool,
    pub name: String,
    pub session_s: u32,
    pub fps: u16,
    pub fps_avg: u16,
    pub fps_low1: u16,
    pub frametime_ms: f32,
    pub fps_win: i32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct GamingSummary {
    pub id: u32,
    pub name: String,
    pub duration_s: u32,
    pub rtss: bool,
    pub fps_avg: u16,
    pub fps_low1: u16,
    pub frametime_avg_ms: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu_temp_max: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpu_temp_max: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpu_load_avg: Option<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RtssAppEntry {
    pub pid: u32,
    pub name: String,
    pub flags: u32,
    pub frames: u32,
    pub frame_time_us: u32,
}

const RTSS_SIG_BE: u32 = 0x5254_5353; // 'RTSS'
const RTSS_SIG_LE: u32 = 0x5353_5452; // 'SSRT' little-endian bytes "RTSS"
const SAMPLE_MIN_MS: u64 = 240;
const START_DEBOUNCE_MS: u64 = 2500;
const STOP_DEBOUNCE_MS: u64 = 3500;
const MAX_SAMPLES: usize = 7200; // ~30 min a 4 campioni/s

#[derive(Clone, Copy)]
struct FtSample {
    at: Instant,
    ft_ms: f32,
}

struct RtssTrack {
    last_frames: u32,
    changed_at: Instant,
}

pub struct GamingTracker {
    rtss_hist: std::collections::HashMap<u32, RtssTrack>,
    candidate_pid: u32,
    candidate_since: Option<Instant>,
    active_pid: u32,
    active_name: String,
    session_start: Option<Instant>,
    last_seen_active: Option<Instant>,
    last_sample_at: Instant,
    samples: VecDeque<FtSample>,
    session_cpu_temp_max: Option<f32>,
    session_gpu_temp_max: Option<f32>,
    session_gpu_load_sum: u64,
    session_gpu_load_cnt: u32,
    session_seq: u32,
    pending_summary: Option<GamingSummary>,
}

const EXCLUDED_EXES: &[&str] = &[
    "explorer.exe",
    "dwm.exe",
    "applicationframehost.exe",
    "searchhost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "taskmgr.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "windowsterminal.exe",
    "code.exe",
    "devenv.exe",
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "discord.exe",
    "spotify.exe",
    "vlc.exe",
    "obs64.exe",
    "desk_panel_agent.exe",
    "desk_panel.exe",
    "msiab.exe",
    "rtss.exe",
    "rtsshooksloader64.exe",
    "steamwebhelper.exe",
];

const GAME_PATH_MARKERS: &[&str] = &[
    "\\steamapps\\common\\",
    "\\epic games\\",
    "\\gog galaxy\\games\\",
    "\\xboxgames\\",
    "\\games\\",
    "\\riot games\\",
    "\\ubisoft game launcher\\games\\",
    "\\ea games\\",
];

pub fn is_excluded_exe(exe_path: &str) -> bool {
    let fname = Path::new(exe_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    fname.is_empty() || EXCLUDED_EXES.iter().any(|&ex| ex == fname)
}

pub fn has_game_path_marker(exe_path: &str) -> bool {
    let low = exe_path.to_ascii_lowercase();
    GAME_PATH_MARKERS.iter().any(|m| low.contains(m))
}

/// Ricava il nome leggibile di un gioco dal percorso o nome dell'exe (es. "HogwartsLegacy-Win64-Shipping.exe").
pub fn clean_game_name(exe_path: &str) -> String {
    let fname = Path::new(exe_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(exe_path);
    let mut base = fname
        .strip_suffix(".exe")
        .or_else(|| fname.strip_suffix(".EXE"))
        .unwrap_or(fname)
        .to_string();

    for suffix in [
        "-Win64-Shipping",
        "-WinGDK-Shipping",
        "_x64",
        "_x86",
        "-x64",
        "_dx12",
        "-dx12",
        "_DX12",
        "-DX12",
    ] {
        if let Some(s) = base.strip_suffix(suffix) {
            base = s.to_string();
        }
    }

    let spaced = base.replace(['_', '-'], " ");
    let mut out = String::new();
    let all_lower = spaced.chars().all(|c| !c.is_uppercase());
    for word in spaced.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        if all_lower {
            let mut chars = word.chars();
            if let Some(c0) = chars.next() {
                for u in c0.to_uppercase() {
                    out.push(u);
                }
                for rest in chars {
                    out.push(rest);
                }
            }
        } else {
            // Spezza leggero CamelCase molto evidente (es. "HogwartsLegacy" -> "Hogwarts Legacy") solo se serve? No, meglio conservativo con spazi tra maiuscole precedute da minuscola solo se lungo
            out.push_str(word);
        }
    }
    let clean: String = out.trim().chars().take(36).collect();
    if clean.is_empty() {
        "Gioco".to_string()
    } else {
        clean
    }
}

fn read_u32_le(buf: &[u8], off: usize) -> Option<u32> {
    let b: [u8; 4] = buf.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(b))
}

/// Estrae le voci di app da un buffer `RTSSSharedMemoryV2`.
pub fn parse_rtss_shared_mem(buf: &[u8]) -> Option<Vec<RtssAppEntry>> {
    if buf.len() < 20 {
        return None;
    }
    let sig = read_u32_le(buf, 0)?;
    if sig != RTSS_SIG_BE && sig != RTSS_SIG_LE {
        return None;
    }
    let ver = read_u32_le(buf, 4)?;
    if ver < 0x0002_0000 {
        return None;
    }
    let entry_size = read_u32_le(buf, 8)? as usize;
    let arr_offset = read_u32_le(buf, 12)? as usize;
    let arr_size = read_u32_le(buf, 16)? as usize;
    if entry_size < 284 || arr_offset >= buf.len() {
        return None;
    }

    let max_entries = ((buf.len() - arr_offset) / entry_size).min(arr_size).min(256);
    let mut entries = Vec::new();
    for i in 0..max_entries {
        let base = arr_offset + i * entry_size;
        let Some(pid) = read_u32_le(buf, base) else { break };
        if pid == 0 {
            continue;
        }
        let name_slice = buf.get(base + 4..base + 264)?;
        let nul = name_slice.iter().position(|&b| b == 0).unwrap_or(name_slice.len());
        let name = String::from_utf8_lossy(&name_slice[..nul]).into_owned();
        let flags = read_u32_le(buf, base + 264).unwrap_or(0);
        let frames = read_u32_le(buf, base + 276).unwrap_or(0);
        let frame_time_us = read_u32_le(buf, base + 280).unwrap_or(0);
        entries.push(RtssAppEntry {
            pid,
            name,
            flags,
            frames,
            frame_time_us,
        });
    }
    Some(entries)
}

fn read_live_rtss() -> Option<Vec<RtssAppEntry>> {
    unsafe {
        let handle = OpenFileMappingA(FILE_MAP_READ.0, false, s!("RTSSSharedMemoryV2")).ok()?;
        let view: MEMORY_MAPPED_VIEW_ADDRESS = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, 0);
        if view.Value.is_null() {
            let _ = CloseHandle(handle);
            return None;
        }

        let hdr = std::slice::from_raw_parts(view.Value as *const u8, 20);
        let out = (|| {
            let sig = read_u32_le(hdr, 0)?;
            if sig != RTSS_SIG_BE && sig != RTSS_SIG_LE {
                return None;
            }
            let ver = read_u32_le(hdr, 4)?;
            if ver < 0x0002_0000 {
                return None;
            }
            let entry_size = read_u32_le(hdr, 8)? as usize;
            let arr_offset = read_u32_le(hdr, 12)? as usize;
            let arr_size = (read_u32_le(hdr, 16)? as usize).min(256);
            if entry_size < 284 || arr_offset > 65536 {
                return None;
            }
            let total_bytes = arr_offset.saturating_add(entry_size.saturating_mul(arr_size));
            if total_bytes > 2 * 1024 * 1024 {
                return None;
            }
            let full = std::slice::from_raw_parts(view.Value as *const u8, total_bytes);
            parse_rtss_shared_mem(full)
        })();

        let _ = UnmapViewOfFile(view);
        let _ = CloseHandle(handle);
        out
    }
}

fn foreground_window_info() -> Option<(u32, String, bool)> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }

        let Ok(hproc): Result<HANDLE, _> = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return None;
        };
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(hproc, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(hproc);
        if ok.is_err() || len == 0 {
            return None;
        }
        let exe_path = String::from_utf16_lossy(&buf[..len as usize]);

        let mut wr = RECT::default();
        let mut fullscreen = false;
        if GetWindowRect(hwnd, &mut wr).is_ok() {
            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                let m = mi.rcMonitor;
                fullscreen = wr.left <= m.left + 2
                    && wr.top <= m.top + 2
                    && wr.right >= m.right - 2
                    && wr.bottom >= m.bottom - 2;
            }
        }
        Some((pid, exe_path, fullscreen))
    }
}

/// Calcola `fps_avg` e `fps_low1` (1% dei frametime peggiori) da una lista di frametime (in ms).
pub fn compute_fps_stats(frametimes_ms: &[f32]) -> (u16, u16) {
    let mut valid: Vec<f32> = frametimes_ms
        .iter()
        .copied()
        .filter(|ft| ft.is_finite() && *ft > 0.1 && *ft < 2000.0)
        .collect();
    if valid.is_empty() {
        return (0, 0);
    }

    let sum: f32 = valid.iter().sum();
    let avg_ft = sum / valid.len() as f32;
    let avg_fps = (1000.0 / avg_ft).round().clamp(1.0, 9999.0) as u16;

    // 1% low = 1000 / media dell'1% dei frametime piu' lenti (piu' alti)
    valid.sort_by(|a, b| b.total_cmp(a));
    let tail_cnt = ((valid.len() as f32) * 0.01).ceil().max(1.0) as usize;
    let tail_avg = valid[..tail_cnt].iter().sum::<f32>() / tail_cnt as f32;
    let low1_fps = (1000.0 / tail_avg).round().clamp(1.0, avg_fps as f32) as u16;
    (avg_fps, low1_fps)
}

/// Costruisce il riepilogo di fine sessione; restituisce `None` per sessioni sotto i 60 secondi.
pub fn finalize_session_summary(
    id: u32,
    name: &str,
    duration_s: u32,
    frametimes_ms: &[f32],
    cpu_temp_max: Option<f32>,
    gpu_temp_max: Option<f32>,
    gpu_load_sum: u64,
    gpu_load_cnt: u32,
) -> Option<GamingSummary> {
    if duration_s < 60 || id == 0 {
        return None;
    }
    let valid_fts: Vec<f32> = frametimes_ms
        .iter()
        .copied()
        .filter(|ft| ft.is_finite() && *ft > 0.1 && *ft < 2000.0)
        .collect();
    let (fps_avg, fps_low1) = compute_fps_stats(&valid_fts);
    let frametime_avg_ms = if valid_fts.is_empty() {
        0.0
    } else {
        let avg = valid_fts.iter().sum::<f32>() / valid_fts.len() as f32;
        (avg * 10.0).round() / 10.0
    };
    let rtss = fps_avg > 0;
    let gpu_load_avg = (gpu_load_cnt > 0)
        .then(|| ((gpu_load_sum as f64 / gpu_load_cnt as f64).round().clamp(0.0, 100.0)) as u8);
    let clean_name: String = if name.trim().is_empty() {
        "Game".into()
    } else {
        name.trim().chars().take(36).collect()
    };
    Some(GamingSummary {
        id,
        name: clean_name,
        duration_s,
        rtss,
        fps_avg,
        fps_low1,
        frametime_avg_ms,
        cpu_temp_max: cpu_temp_max.map(|t| (t * 10.0).round() / 10.0),
        gpu_temp_max: gpu_temp_max.map(|t| (t * 10.0).round() / 10.0),
        gpu_load_avg,
    })
}

fn update_max_temp(slot: &mut Option<f32>, v: Option<f32>) {
    let Some(t) = v.filter(|x| x.is_finite() && *x > 0.0 && *x < 150.0) else {
        return;
    };
    *slot = Some(match *slot {
        Some(prev) => prev.max(t),
        None => t,
    });
}

impl GamingTracker {
    pub fn new() -> Self {
        Self {
            rtss_hist: std::collections::HashMap::new(),
            candidate_pid: 0,
            candidate_since: None,
            active_pid: 0,
            active_name: String::new(),
            session_start: None,
            last_seen_active: None,
            last_sample_at: Instant::now() - Duration::from_secs(1),
            samples: VecDeque::with_capacity(512),
            session_cpu_temp_max: None,
            session_gpu_temp_max: None,
            session_gpu_load_sum: 0,
            session_gpu_load_cnt: 0,
            session_seq: 0,
            pending_summary: None,
        }
    }

    pub fn take_pending_summary(&mut self) -> Option<GamingSummary> {
        self.pending_summary.take()
    }

    pub fn poll(
        &mut self,
        cpu_temp: Option<f32>,
        gpu_load: Option<u32>,
        gpu_temp: Option<f32>,
        fps_win: i32,
        collect_rtss: bool,
    ) -> GamingMetrics {
        let now = Instant::now();
        let fps_win = fps_win.clamp(0, 2);

        let rtss_entries = if collect_rtss {
            read_live_rtss()
        } else {
            None
        };
        let rtss_open = rtss_entries.is_some();

        // Aggiorna timestamp avanzamento frame per ogni voce RTSS
        let mut live_pids = std::collections::HashSet::new();
        if let Some(ref entries) = rtss_entries {
            for e in entries {
                live_pids.insert(e.pid);
                let tr = self.rtss_hist.entry(e.pid).or_insert_with(|| RtssTrack {
                    last_frames: e.frames,
                    changed_at: now,
                });
                if e.frames != tr.last_frames {
                    tr.last_frames = e.frames;
                    tr.changed_at = now;
                }
            }
        }
        self.rtss_hist.retain(|pid, _| live_pids.contains(pid));

        let fg = foreground_window_info();
        let mut detected: Option<(u32, String, Option<f32>)> = None;

        if let Some((pid, path, fullscreen)) = fg {
            if !is_excluded_exe(&path) {
                let rtss_match = rtss_entries.as_ref().and_then(|list| {
                    list.iter().find(|e| e.pid == pid).and_then(|e| {
                        let recent = self
                            .rtss_hist
                            .get(&pid)
                            .map(|t| now.duration_since(t.changed_at) <= Duration::from_millis(2500))
                            .unwrap_or(false);
                        if recent && e.frame_time_us > 0 {
                            Some(e)
                        } else {
                            None
                        }
                    })
                });

                if let Some(e) = rtss_match {
                    let ft_ms = (e.frame_time_us as f32) / 1000.0;
                    let src_name = if !e.name.is_empty() { &e.name } else { &path };
                    detected = Some((pid, clean_game_name(src_name), Some(ft_ms)));
                } else {
                    let game_hint = has_game_path_marker(&path)
                        || (fullscreen && gpu_load.unwrap_or(0) >= 35);
                    if game_hint {
                        detected = Some((pid, clean_game_name(&path), None));
                    }
                }
            }
        }

        // Gestione debounce ingresso / uscita gioco
        if let Some((pid, name, ft_opt)) = detected {
            if self.active_pid == pid {
                self.last_seen_active = Some(now);
                self.active_name = name;
            } else {
                if self.candidate_pid != pid {
                    self.candidate_pid = pid;
                    self.candidate_since = Some(now);
                }
                if self
                    .candidate_since
                    .map(|t| now.duration_since(t) >= Duration::from_millis(START_DEBOUNCE_MS))
                    .unwrap_or(false)
                {
                    self.active_pid = pid;
                    self.active_name = name;
                    self.session_start = Some(now);
                    self.last_seen_active = Some(now);
                    self.samples.clear();
                    self.session_cpu_temp_max = None;
                    self.session_gpu_temp_max = None;
                    self.session_gpu_load_sum = 0;
                    self.session_gpu_load_cnt = 0;
                }
            }

            if self.active_pid == pid {
                update_max_temp(&mut self.session_cpu_temp_max, cpu_temp);
                update_max_temp(&mut self.session_gpu_temp_max, gpu_temp);
                if let Some(gl) = gpu_load {
                    self.session_gpu_load_sum += u64::from(gl.min(100));
                    self.session_gpu_load_cnt += 1;
                }
                if let Some(ft_ms) = ft_opt {
                    if now.duration_since(self.last_sample_at) >= Duration::from_millis(SAMPLE_MIN_MS) {
                        self.last_sample_at = now;
                        if self.samples.len() >= MAX_SAMPLES {
                            self.samples.pop_front();
                        }
                        self.samples.push_back(FtSample { at: now, ft_ms });
                    }
                }
            }
        } else {
            self.candidate_pid = 0;
            self.candidate_since = None;
            if self.active_pid != 0 {
                let expired = self
                    .last_seen_active
                    .map(|t| now.duration_since(t) >= Duration::from_millis(STOP_DEBOUNCE_MS))
                    .unwrap_or(true);
                if expired {
                    let duration_s = match (self.session_start, self.last_seen_active) {
                        (Some(s), Some(e)) => e.saturating_duration_since(s).as_secs() as u32,
                        (Some(s), None) => now.saturating_duration_since(s).as_secs() as u32,
                        _ => 0,
                    };
                    let fts: Vec<f32> = self.samples.iter().map(|s| s.ft_ms).collect();
                    let next_id = self.session_seq.wrapping_add(1).max(1);
                    if let Some(sum) = finalize_session_summary(
                        next_id,
                        &self.active_name,
                        duration_s,
                        &fts,
                        self.session_cpu_temp_max,
                        self.session_gpu_temp_max,
                        self.session_gpu_load_sum,
                        self.session_gpu_load_cnt,
                    ) {
                        self.session_seq = next_id;
                        self.pending_summary = Some(sum);
                    }
                    self.active_pid = 0;
                    self.active_name.clear();
                    self.session_start = None;
                    self.last_seen_active = None;
                    self.samples.clear();
                    self.session_cpu_temp_max = None;
                    self.session_gpu_temp_max = None;
                    self.session_gpu_load_sum = 0;
                    self.session_gpu_load_cnt = 0;
                }
            }
        }

        if self.active_pid == 0 {
            return GamingMetrics {
                active: false,
                rtss: rtss_open,
                fps_win,
                ..Default::default()
            };
        }

        let session_s = self
            .session_start
            .map(|t| now.duration_since(t).as_secs() as u32)
            .unwrap_or(0);

        let cutoff = match fps_win {
            0 => Some(Duration::from_secs(5)),
            1 => Some(Duration::from_secs(30)),
            _ => None,
        };
        let win_fts: Vec<f32> = self
            .samples
            .iter()
            .filter(|s| {
                cutoff
                    .map(|d| now.duration_since(s.at) <= d)
                    .unwrap_or(true)
            })
            .map(|s| s.ft_ms)
            .collect();

        let (fps_avg, fps_low1) = compute_fps_stats(&win_fts);
        let (fps, frametime_ms) = self
            .samples
            .back()
            .map(|s| {
                let f = (1000.0 / s.ft_ms).round().clamp(0.0, 9999.0) as u16;
                let ft = (s.ft_ms * 10.0).round() / 10.0;
                (f, ft)
            })
            .unwrap_or((0, 0.0));

        GamingMetrics {
            active: true,
            rtss: rtss_open,
            name: self.active_name.clone(),
            session_s,
            fps,
            fps_avg,
            fps_low1,
            frametime_ms,
            fps_win,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synthetic_rtss_shared_memory_v2() {
        let entry_size = 296usize;
        let arr_off = 32usize;
        let mut buf = vec![0u8; arr_off + entry_size * 2];
        buf[0..4].copy_from_slice(&RTSS_SIG_BE.to_le_bytes());
        buf[4..8].copy_from_slice(&0x0002_0010u32.to_le_bytes());
        buf[8..12].copy_from_slice(&(entry_size as u32).to_le_bytes());
        buf[12..16].copy_from_slice(&(arr_off as u32).to_le_bytes());
        buf[16..20].copy_from_slice(&2u32.to_le_bytes());

        // Entry 0: gioco attivo a 144 FPS (~6944 us)
        buf[arr_off..arr_off + 4].copy_from_slice(&4242u32.to_le_bytes());
        let name = b"C:\\Games\\Cyberpunk2077\\Cyberpunk2077.exe";
        buf[arr_off + 4..arr_off + 4 + name.len()].copy_from_slice(name);
        buf[arr_off + 264..arr_off + 268].copy_from_slice(&1u32.to_le_bytes());
        buf[arr_off + 276..arr_off + 280].copy_from_slice(&12345u32.to_le_bytes());
        buf[arr_off + 280..arr_off + 284].copy_from_slice(&6944u32.to_le_bytes());

        let parsed = parse_rtss_shared_mem(&buf).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].pid, 4242);
        assert_eq!(parsed[0].frames, 12345);
        assert_eq!(parsed[0].frame_time_us, 6944);
        assert!(parsed[0].name.ends_with("Cyberpunk2077.exe"));
    }

    #[test]
    fn computes_avg_and_one_percent_low() {
        // 99 frame da 7.0 ms (~142.8 FPS) + 1 picco da 20.0 ms (50 FPS) -> avg ~140, 1% low = 50
        let mut fts = vec![7.0f32; 99];
        fts.push(20.0);
        let (avg, low1) = compute_fps_stats(&fts);
        assert!((138..=142).contains(&avg), "avg={}", avg);
        assert_eq!(low1, 50);
    }

    #[test]
    fn cleans_game_exe_names() {
        assert_eq!(
            clean_game_name("D:\\SteamLibrary\\steamapps\\common\\HogwartsLegacy-Win64-Shipping.exe"),
            "HogwartsLegacy"
        );
        assert_eq!(clean_game_name("C:\\Games\\cyberpunk_2077_dx12.exe"), "Cyberpunk 2077");
        assert_eq!(clean_game_name("eldenring.exe"), "Eldenring");
    }

    #[test]
    fn excludes_non_game_processes_and_detects_game_paths() {
        assert!(is_excluded_exe("C:\\Windows\\explorer.exe"));
        assert!(is_excluded_exe("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"));
        assert!(is_excluded_exe("desk_panel_agent.exe"));
        assert!(!is_excluded_exe("D:\\Games\\DOOM\\DOOMEternalx64vk.exe"));
        assert!(has_game_path_marker("E:\\SteamLibrary\\steamapps\\common\\Hades\\Hades.exe"));
        assert!(!has_game_path_marker("C:\\Windows\\System32\\notepad.exe"));
    }

    #[test]
    fn summary_discarded_for_short_session() {
        let fts = vec![8.0f32; 50];
        assert!(finalize_session_summary(1, "Hades", 59, &fts, Some(68.0), Some(72.0), 800, 10).is_none());
        assert!(finalize_session_summary(0, "Hades", 120, &fts, Some(68.0), Some(72.0), 800, 10).is_none());
    }

    #[test]
    fn summary_with_rtss_computes_fps_low1_frametime_and_max_temps() {
        let mut fts = vec![7.0f32; 99];
        fts.push(20.0);
        let sum = finalize_session_summary(
            4,
            "Cyberpunk 2077",
            1845,
            &fts,
            Some(74.4),
            Some(69.8),
            92 + 88,
            2,
        )
        .expect("summary expected");
        assert_eq!(sum.id, 4);
        assert_eq!(sum.name, "Cyberpunk 2077");
        assert_eq!(sum.duration_s, 1845);
        assert!(sum.rtss);
        assert!((138..=142).contains(&sum.fps_avg));
        assert_eq!(sum.fps_low1, 50);
        assert!((sum.frametime_avg_ms - 7.1).abs() < 0.05);
        assert_eq!(sum.cpu_temp_max, Some(74.4));
        assert_eq!(sum.gpu_temp_max, Some(69.8));
        assert_eq!(sum.gpu_load_avg, Some(90));
    }

    #[test]
    fn summary_without_rtss_keeps_duration_and_peak_temps() {
        let sum = finalize_session_summary(7, "Elden Ring", 900, &[], None, Some(76.2), 270, 3)
            .expect("summary without RTSS expected");
        assert_eq!(sum.id, 7);
        assert!(!sum.rtss);
        assert_eq!(sum.fps_avg, 0);
        assert_eq!(sum.fps_low1, 0);
        assert_eq!(sum.frametime_avg_ms, 0.0);
        assert_eq!(sum.cpu_temp_max, None);
        assert_eq!(sum.gpu_temp_max, Some(76.2));
        assert_eq!(sum.gpu_load_avg, Some(90));
    }
}
