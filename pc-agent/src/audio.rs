use serde::{Deserialize, Serialize};
use crate::supervise::{spawn_supervised, LockExt};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::core::{Interface, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, AudioSessionStateActive, AudioSessionStateExpired,
    IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume,
    MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioChannel {
    pub id: String,
    pub name: String,
    pub vol: i32,
    pub mute: bool,
}

enum AudioCmd {
    SetVolume(String, i32),
    ToggleMute(String),
}

pub struct AudioController {
    channels: Arc<Mutex<Vec<AudioChannel>>>,
    tx: Sender<AudioCmd>,
}

fn proc_id_and_label(proc_name: &str) -> (String, String) {
    let stem = Path::new(proc_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("system")
        .to_ascii_lowercase();

    match stem.as_str() {
        "chrome" => ("chrome".into(), "Chrome".into()),
        "spotify" => ("spotify".into(), "Spotify".into()),
        "msedge" => ("edge".into(), "Edge".into()),
        "firefox" => ("firefox".into(), "Firefox".into()),
        "brave" => ("brave".into(), "Brave".into()),
        "opera" => ("opera".into(), "Opera".into()),
        "discord" => ("discord".into(), "Discord".into()),
        "vlc" => ("vlc".into(), "VLC".into()),
        "explorer" | "audiodg" | "system" | "" => ("system".into(), "Sistema".into()),
        other => {
            let id: String = other.chars().take(20).collect();
            let raw_clean = other.replace(['_', '-'], " ");
            let mut title = String::new();
            for word in raw_clean.split_whitespace() {
                if !title.is_empty() {
                    title.push(' ');
                }
                let mut chs = word.chars();
                if let Some(first) = chs.next() {
                    for u in first.to_uppercase() {
                        title.push(u);
                    }
                    for rest in chs {
                        title.push(rest);
                    }
                }
            }
            let clean: String = title.chars().take(14).collect();
            (id, if clean.is_empty() { "App".into() } else { clean })
        }
    }
}

unsafe fn pid_to_exe_name(pid: u32) -> String {
    if pid == 0 {
        return "explorer.exe".into();
    }
    let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
        return "explorer.exe".into();
    };
    let mut buf = [0u16; 260];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
    let _ = CloseHandle(h);
    if ok.is_ok() && len > 0 {
        String::from_utf16_lossy(&buf[..len as usize])
    } else {
        "explorer.exe".into()
    }
}

impl AudioController {
    pub fn new() -> Self {
        let channels = Arc::new(Mutex::new(Vec::new()));
        let ch_clone = Arc::clone(&channels);
        let (tx, rx) = mpsc::channel();

        spawn_supervised("audio", move || Self::worker_loop(&ch_clone, &rx));

        Self { channels, tx }
    }

    pub fn get_channels(&self) -> Vec<AudioChannel> {
        self.channels.lock_ok().clone()
    }

    pub fn find_channel_for_app(&self, app_name: &str) -> Option<AudioChannel> {
        let list = self.channels.lock_ok();
        if list.is_empty() {
            return None;
        }
        let low = app_name.to_ascii_lowercase();
        if !low.is_empty() {
            for ch in list.iter().skip(1) {
                let cname = ch.name.to_ascii_lowercase();
                if low.contains(&ch.id) || ch.id.contains(&low) || low.contains(&cname) {
                    return Some(ch.clone());
                }
            }
        }
        Some(list[0].clone())
    }

    pub fn set_volume(&self, target_id: &str, vol_pct: i32) {
        let _ = self
            .tx
            .send(AudioCmd::SetVolume(target_id.to_string(), vol_pct.clamp(0, 100)));
    }

    pub fn toggle_mute(&self, target_id: &str) {
        let _ = self.tx.send(AudioCmd::ToggleMute(target_id.to_string()));
    }

    pub fn is_mic_muted() -> bool {
        unsafe {
            let Ok(en) =
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            else {
                return false;
            };
            let Ok(dev) = en.GetDefaultAudioEndpoint(eCapture, eConsole) else {
                return false;
            };
            let Ok(ev) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) else {
                return false;
            };
            ev.GetMute().map(|b| b.as_bool()).unwrap_or(false)
        }
    }

    pub fn toggle_mic_mute() -> Option<bool> {
        unsafe {
            let en =
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let dev = en.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?;
            let ev = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()?;
            let cur = ev.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            let next = !cur;
            if ev.SetMute(next, std::ptr::null()).is_ok() {
                Some(next)
            } else {
                None
            }
        }
    }

    fn worker_loop(channels: &Arc<Mutex<Vec<AudioChannel>>>, rx: &Receiver<AudioCmd>) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }

        loop {
            let mut pending = Vec::new();
            while let Ok(cmd) = rx.try_recv() {
                pending.push(cmd);
            }

            unsafe {
                if let Ok(en) =
                    CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
                {
                    if let Ok(dev) = en.GetDefaultAudioEndpoint(eRender, eConsole) {
                        let ep_vol = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok();
                        let sess_mgr = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).ok();

                        struct GroupEntry {
                            name: String,
                            vol: i32,
                            mute: bool,
                            active: bool,
                            vols: Vec<ISimpleAudioVolume>,
                        }

                        let mut groups: BTreeMap<String, GroupEntry> = BTreeMap::new();

                        if let Some(mgr) = sess_mgr {
                            if let Ok(s_enum) = mgr.GetSessionEnumerator() {
                                let count = s_enum.GetCount().unwrap_or(0);
                                for i in 0..count {
                                    if let Ok(ctrl) = s_enum.GetSession(i) {
                                        let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                                            continue;
                                        };
                                        let Ok(sv) = ctrl.cast::<ISimpleAudioVolume>() else {
                                            continue;
                                        };
                                        let pid = ctrl2.GetProcessId().unwrap_or(0);
                                        let state = ctrl2.GetState().unwrap_or_default();
                                        if state == AudioSessionStateExpired {
                                            continue;
                                        }
                                        let is_active = state == AudioSessionStateActive;
                                        let exe = pid_to_exe_name(pid);
                                        let (aid, label) = proc_id_and_label(&exe);
                                        let v = (sv.GetMasterVolume().unwrap_or(1.0) * 100.0).round() as i32;
                                        let m = sv.GetMute().map(|b| b.as_bool()).unwrap_or(false);

                                        let entry = groups.entry(aid).or_insert_with(|| GroupEntry {
                                            name: label,
                                            vol: v,
                                            mute: m,
                                            active: is_active,
                                            vols: Vec::new(),
                                        });
                                        if is_active {
                                            entry.active = true;
                                            entry.vol = v;
                                            entry.mute = m;
                                        }
                                        entry.vols.push(sv);
                                    }
                                }
                            }
                        }

                        for cmd in pending {
                            match cmd {
                                AudioCmd::SetVolume(tid, val) => {
                                    let scalar = (val.clamp(0, 100) as f32) / 100.0;
                                    if tid == "master" {
                                        if let Some(ref ev) = ep_vol {
                                            let _ = ev.SetMasterVolumeLevelScalar(scalar, std::ptr::null());
                                        }
                                    } else if let Some(g) = groups.get_mut(&tid) {
                                        for sv in &g.vols {
                                            let _ = sv.SetMasterVolume(scalar, std::ptr::null());
                                        }
                                        g.vol = val;
                                    }
                                }
                                AudioCmd::ToggleMute(tid) => {
                                    if tid == "master" {
                                        if let Some(ref ev) = ep_vol {
                                            let cur = ev.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                                            let _ = ev.SetMute(!cur, std::ptr::null());
                                        }
                                    } else if tid == "mic" {
                                        let _ = Self::toggle_mic_mute();
                                    } else if let Some(g) = groups.get_mut(&tid) {
                                        let next_m = !g.mute;
                                        for sv in &g.vols {
                                            let _ = sv.SetMute(next_m, std::ptr::null());
                                        }
                                        g.mute = next_m;
                                    }
                                }
                            }
                        }

                        let mut out = Vec::with_capacity(6);
                        if let Some(ref ev) = ep_vol {
                            let m_vol = (ev.GetMasterVolumeLevelScalar().unwrap_or(1.0) * 100.0).round() as i32;
                            let m_mute = ev.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                            out.push(AudioChannel {
                                id: "master".into(),
                                name: "Master".into(),
                                vol: m_vol,
                                mute: m_mute,
                            });
                        }

                        let mut sorted: Vec<(String, GroupEntry)> = groups
                            .into_iter()
                            .filter(|(id, g)| id != "system" || g.active || g.mute)
                            .collect();
                        sorted.sort_by(|a, b| {
                            let a_sys = a.0 == "system";
                            let b_sys = b.0 == "system";
                            a_sys.cmp(&b_sys).then_with(|| b.1.active.cmp(&a.1.active)).then_with(|| a.1.name.cmp(&b.1.name))
                        });

                        for (id, g) in sorted {
                            if out.len() >= 6 {
                                break;
                            }
                            out.push(AudioChannel {
                                id,
                                name: g.name,
                                vol: g.vol,
                                mute: g.mute,
                            });
                        }

                        *channels.lock_ok() = out;
                    }
                }
            }

            if let Ok(cmd) = rx.recv_timeout(Duration::from_millis(350)) {
                // Rimettiamo in testa elaborandolo subito al prossimo giro
                match cmd {
                    AudioCmd::SetVolume(t, v) => Self::apply_quick(&t, Some(v), false),
                    AudioCmd::ToggleMute(t) => Self::apply_quick(&t, None, true),
                }
            }
        }

        #[allow(unreachable_code)]
        unsafe {
            CoUninitialize();
        }
    }

    fn apply_quick(tid: &str, set_vol: Option<i32>, toggle_mute: bool) {
        unsafe {
            let Ok(en) =
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            else {
                return;
            };
            if tid == "mic" && toggle_mute {
                let _ = Self::toggle_mic_mute();
                return;
            }
            let Ok(dev) = en.GetDefaultAudioEndpoint(eRender, eConsole) else {
                return;
            };
            if tid == "master" {
                if let Ok(ev) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    if let Some(v) = set_vol {
                        let _ = ev.SetMasterVolumeLevelScalar((v as f32) / 100.0, std::ptr::null());
                    }
                    if toggle_mute {
                        let cur = ev.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                        let _ = ev.SetMute(!cur, std::ptr::null());
                    }
                }
            } else if let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) {
                if let Ok(s_enum) = mgr.GetSessionEnumerator() {
                    let count = s_enum.GetCount().unwrap_or(0);
                    let mut target_mute: Option<bool> = None;
                    for i in 0..count {
                        if let Ok(ctrl) = s_enum.GetSession(i) {
                            let (Ok(ctrl2), Ok(sv)) =
                                (ctrl.cast::<IAudioSessionControl2>(), ctrl.cast::<ISimpleAudioVolume>())
                            else {
                                continue;
                            };
                            let exe = pid_to_exe_name(ctrl2.GetProcessId().unwrap_or(0));
                            let (aid, _) = proc_id_and_label(&exe);
                            if aid == tid {
                                if let Some(v) = set_vol {
                                    let _ = sv.SetMasterVolume((v as f32) / 100.0, std::ptr::null());
                                }
                                if toggle_mute {
                                    let nm = *target_mute.get_or_insert_with(|| {
                                        !sv.GetMute().map(|b| b.as_bool()).unwrap_or(false)
                                    });
                                    let _ = sv.SetMute(nm, std::ptr::null());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
