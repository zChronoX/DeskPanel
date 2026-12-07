use crate::config::{is_autostart_enabled, save_config, set_autostart_enabled};
use crate::daemon::{ipc_request, DaemonShared};
use crate::i18n::{resolve_app_lang, tr, TextKey};
use crate::supervise::LockExt;

use serde_json::json;
use std::env;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIcon, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DispatchMessageW, GetCursorPos, GetMessageW, KillTimer, PostQuitMessage,
    RegisterClassW, SetForegroundWindow, SetMenuDefaultItem, SetTimer, TrackPopupMenu,
    TranslateMessage, CW_USEDEFAULT, HICON, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING,
    MF_UNCHECKED, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_COMMAND, WM_DESTROY, WM_LBUTTONDBLCLK,
    WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER, WM_USER, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};

// FFI diretto per notifiche di sessione Windows (Win+L) e stato alimentazione monitor
#[repr(C)]
#[derive(Copy, Clone, PartialEq, Eq)]
struct WinGuid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

// GUID_CONSOLE_DISPLAY_STATE: {6FE69556-704A-47A0-8F24-C28D936FDA47}
const GUID_CONSOLE_DISPLAY_STATE: WinGuid = WinGuid {
    data1: 0x6FE69556,
    data2: 0x704A,
    data3: 0x47A0,
    data4: [0x8F, 0x24, 0xC2, 0x8D, 0x93, 0x6F, 0xDA, 0x47],
};

#[repr(C)]
struct PowerBroadcastSetting {
    power_setting: WinGuid,
    data_length: u32,
    data: [u8; 4],
}

#[link(name = "wtsapi32")]
extern "system" {
    fn WTSRegisterSessionNotification(hwnd: isize, dw_flags: u32) -> i32;
    fn WTSUnRegisterSessionNotification(hwnd: isize) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterPowerSettingNotification(
        h_recipient: isize,
        power_setting_guid: *const WinGuid,
        flags: u32,
    ) -> isize;
    fn UnregisterPowerSettingNotification(handle: isize) -> i32;
}

const NOTIFY_FOR_THIS_SESSION: u32 = 0;
const DEVICE_NOTIFY_WINDOW_HANDLE: u32 = 0;

const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
const WTS_SESSION_LOCK: usize = 0x7;
const WTS_SESSION_UNLOCK: usize = 0x8;

const WM_POWERBROADCAST: u32 = 0x0218;
const PBT_APMSUSPEND: usize = 0x0004;
const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;
const PBT_POWERSETTINGCHANGE: usize = 0x8013;

const WM_TRAYICON: u32 = WM_USER + 42;

const IDM_OPEN_SETTINGS: usize = 1001;
const IDM_DISCOVER_WIFI: usize = 1002;
const IDM_TOGGLE_PAWNIO: usize = 1003;
const IDM_TOGGLE_AUTOSTART: usize = 1004;
const IDM_LAUNCH_SIM: usize = 1005;
const IDM_UPDATE_AVAILABLE: usize = 1006;
const IDM_BOARD_WAKE: usize = 1010;
const IDM_BOARD_AMBIENT: usize = 1011;
const IDM_BOARD_BLACKOUT: usize = 1012;
const IDM_TOGGLE_DARK_BOARD: usize = 1013;
const IDM_EXIT: usize = 1099;

static GLOBAL_SHARED: OnceLock<Arc<DaemonShared>> = OnceLock::new();

fn find_simulator_exe() -> Option<PathBuf> {
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            let s1 = dir.join("desk_panel.exe");
            if s1.exists() {
                return Some(s1);
            }
            if let Some(root) = dir.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
                let s2 = root.join("firmware").join("build").join("desk_panel.exe");
                if s2.exists() {
                    return Some(s2);
                }
            }
        }
    }
    let rel = PathBuf::from("firmware/build/desk_panel.exe");
    if rel.exists() {
        return Some(rel);
    }
    None
}

unsafe fn build_tray_hicon(connected: bool) -> HICON {
    const W: usize = 32;
    const H: usize = 32;
    let mut xor_bgra = [0u8; W * H * 4];
    let and_mask = [0u8; (W * H) / 8];

    let (dr, dg, db): (u8, u8, u8) = if connected {
        (61, 214, 140) // Verde smeraldo
    } else {
        (151, 169, 191) // Grigio-azzurro in attesa
    };

    for y in 0..H {
        for x in 0..W {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;

            let cx = fx.clamp(9.0, 23.0);
            let cy = fy.clamp(9.0, 23.0);
            let dist_sq = (fx - cx).powi(2) + (fy - cy).powi(2);

            let mut r = 0u8;
            let mut g = 0u8;
            let mut b = 0u8;
            let mut a = 0u8;

            if dist_sq <= 56.0 && (2..30).contains(&x) && (2..30).contains(&y) {
                a = 250;
                r = 14;
                g = 34;
                b = 54;
                if dist_sq >= 38.0 || x <= 3 || x >= 28 || y <= 3 || y >= 28 {
                    r = 76;
                    g = 155;
                    b = 255;
                }
            }

            let adx = fx - 16.0;
            let ady = fy - 16.0;
            let ar = (adx * adx + ady * ady).sqrt();
            if (7.2..=9.8).contains(&ar) && !(ady > 3.5 && adx.abs() < 5.5) {
                r = 76;
                g = 155;
                b = 255;
                a = 255;
            }

            let ddx = fx - 24.5;
            let ddy = fy - 24.5;
            let drad = (ddx * ddx + ddy * ddy).sqrt();
            if drad <= 4.6 {
                r = dr;
                g = dg;
                b = db;
                a = 255;
            } else if drad <= 5.8 {
                r = 11;
                g = 25;
                b = 44;
                a = 255;
            }

            let idx = (y * W + x) * 4;
            xor_bgra[idx] = b;
            xor_bgra[idx + 1] = g;
            xor_bgra[idx + 2] = r;
            xor_bgra[idx + 3] = a;
        }
    }

    CreateIcon(None, W as i32, H as i32, 1, 32, and_mask.as_ptr(), xor_bgra.as_ptr())
        .unwrap_or_default()
}

fn fill_tip(dst: &mut [u16; 128], text: &str) {
    dst.fill(0);
    for (i, ch) in text.encode_utf16().take(126).enumerate() {
        dst[i] = ch;
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn trigger_pc_sleep_sync(sh: &Arc<DaemonShared>, asleep: bool) {
    let sync_mode = sh.cfg.lock_ok().pc_power_sync;
    if sync_mode <= 0 {
        return;
    }
    if asleep {
        sh.request_power_mode(if sync_mode == 2 { "blackout" } else { "ambient" });
    } else {
        sh.request_power_mode("wake");
    }
}

unsafe fn show_context_menu(hwnd: HWND, sh: &Arc<DaemonShared>) {
    let Ok(hmenu) = CreatePopupMenu() else { return };

    let conn = sh.connected.load(Ordering::Relaxed);
    let tgt = sh.active_target.lock_ok().clone();
    let (cpu_t, dark_board, lang_cfg) = {
        let g = sh.cfg.lock_ok();
        (g.cpu_temp, g.board.theme == 1, g.app_lang)
    };
    let lang = resolve_app_lang(lang_cfg);

    let upd = sh.app_update.lock_ok().clone();
    if upd.state == "available" && !upd.latest_version.is_empty() {
        let upd_txt = format!("{} {}", tr(lang, TextKey::TrayUpdateAvailableFmt), upd.latest_version);
        let upd_w = to_wide(&upd_txt);
        let _ = AppendMenuW(hmenu, MF_STRING, IDM_UPDATE_AVAILABLE, PCWSTR(upd_w.as_ptr()));
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);
    }

    let status_txt = if conn {
        format!("{} ({})", tr(lang, TextKey::TrayConnectedFmt), tgt)
    } else {
        format!("{} ({})", tr(lang, TextKey::TraySearchingFmt), tgt)
    };
    let status_w = to_wide(&status_txt);
    let _ = AppendMenuW(hmenu, MF_STRING | MF_GRAYED, 0, PCWSTR(status_w.as_ptr()));
    let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);

    let open_w = to_wide(tr(lang, TextKey::TrayOpenSettings));
    let _ = AppendMenuW(hmenu, MF_STRING, IDM_OPEN_SETTINGS, PCWSTR(open_w.as_ptr()));
    let _ = SetMenuDefaultItem(hmenu, IDM_OPEN_SETTINGS as u32, 0);

    let disc_w = to_wide(tr(lang, TextKey::TrayDiscoverWifi));
    let _ = AppendMenuW(hmenu, MF_STRING, IDM_DISCOVER_WIFI, PCWSTR(disc_w.as_ptr()));

    if find_simulator_exe().is_some() {
        let sim_w = to_wide(tr(lang, TextKey::TrayLaunchSim));
        let _ = AppendMenuW(hmenu, MF_STRING, IDM_LAUNCH_SIM, PCWSTR(sim_w.as_ptr()));
    }

    let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);

    // Controlli rapidi display Board dalla Tray
    let wake_w = to_wide(tr(lang, TextKey::TrayBoardWake));
    let _ = AppendMenuW(hmenu, MF_STRING, IDM_BOARD_WAKE, PCWSTR(wake_w.as_ptr()));
    let amb_w = to_wide(tr(lang, TextKey::TrayBoardAmbient));
    let _ = AppendMenuW(hmenu, MF_STRING, IDM_BOARD_AMBIENT, PCWSTR(amb_w.as_ptr()));
    let blk_w = to_wide(tr(lang, TextKey::TrayBoardBlackout));
    let _ = AppendMenuW(hmenu, MF_STRING, IDM_BOARD_BLACKOUT, PCWSTR(blk_w.as_ptr()));
    let dark_w = to_wide(tr(lang, TextKey::TrayDarkBoard));
    let _ = AppendMenuW(
        hmenu,
        MF_STRING | if dark_board { MF_CHECKED } else { MF_UNCHECKED },
        IDM_TOGGLE_DARK_BOARD,
        PCWSTR(dark_w.as_ptr()),
    );

    let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);

    let pawn_w = to_wide(tr(lang, TextKey::TrayPawnIo));
    let _ = AppendMenuW(
        hmenu,
        MF_STRING | if cpu_t { MF_CHECKED } else { MF_UNCHECKED },
        IDM_TOGGLE_PAWNIO,
        PCWSTR(pawn_w.as_ptr()),
    );

    let autostart = is_autostart_enabled();
    let auto_w = to_wide(tr(lang, TextKey::TrayAutostart));
    let _ = AppendMenuW(
        hmenu,
        MF_STRING | if autostart { MF_CHECKED } else { MF_UNCHECKED },
        IDM_TOGGLE_AUTOSTART,
        PCWSTR(auto_w.as_ptr()),
    );

    let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);
    let exit_w = to_wide(tr(lang, TextKey::TrayExit));
    let _ = AppendMenuW(hmenu, MF_STRING, IDM_EXIT, PCWSTR(exit_w.as_ptr()));

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let _ = TrackPopupMenu(hmenu, TPM_BOTTOMALIGN | TPM_LEFTALIGN, pt.x, pt.y, 0, hwnd, None);
    let _ = DestroyMenu(hmenu);
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    static mut CUR_CONN: Option<bool> = None;
    static CUR_TIP: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
    static mut CUR_ICON: HICON = HICON(std::ptr::null_mut());
    static mut PC_SLEEPING: bool = false;

    match msg {
        WM_TRAYICON => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if let Some(sh) = GLOBAL_SHARED.get() {
                if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                    sh.open_settings_window();
                } else if ev == WM_RBUTTONUP {
                    show_context_menu(hwnd, sh);
                }
            }
            LRESULT(0)
        }
        WM_WTSSESSION_CHANGE => {
            if let Some(sh) = GLOBAL_SHARED.get() {
                if wparam.0 == WTS_SESSION_LOCK {
                    PC_SLEEPING = true;
                    trigger_pc_sleep_sync(sh, true);
                } else if wparam.0 == WTS_SESSION_UNLOCK {
                    PC_SLEEPING = false;
                    trigger_pc_sleep_sync(sh, false);
                }
            }
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            if let Some(sh) = GLOBAL_SHARED.get() {
                match wparam.0 {
                    PBT_APMSUSPEND => {
                        PC_SLEEPING = true;
                        trigger_pc_sleep_sync(sh, true);
                    }
                    PBT_APMRESUMEAUTOMATIC => {
                        if PC_SLEEPING {
                            PC_SLEEPING = false;
                            trigger_pc_sleep_sync(sh, false);
                        }
                    }
                    PBT_POWERSETTINGCHANGE if lparam.0 != 0 => {
                        let pbs = &*(lparam.0 as *const PowerBroadcastSetting);
                        if pbs.power_setting == GUID_CONSOLE_DISPLAY_STATE && pbs.data_length >= 4 {
                            let state = u32::from_le_bytes(pbs.data);
                            if state == 0 {
                                // 0 = Display PC spento
                                PC_SLEEPING = true;
                                trigger_pc_sleep_sync(sh, true);
                            } else if state == 1 && PC_SLEEPING {
                                // 1 = Display PC riacceso
                                PC_SLEEPING = false;
                                trigger_pc_sleep_sync(sh, false);
                            }
                        }
                    }
                    _ => {}
                }
            }
            LRESULT(1)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            if let Some(sh) = GLOBAL_SHARED.get() {
                match id {
                    IDM_OPEN_SETTINGS => sh.open_settings_window(),
                    IDM_UPDATE_AVAILABLE => sh.open_settings_on_page(7),
                    IDM_DISCOVER_WIFI => {
                        let _ = ipc_request(&json!({"op": "discover_now"}));
                        sh.force_reconnect.store(true, Ordering::Relaxed);
                    }
                    IDM_LAUNCH_SIM => {
                        if let Some(sim) = find_simulator_exe() {
                            let _ = Command::new(&sim)
                                .current_dir(sim.parent().unwrap_or(&sim))
                                .spawn();
                        }
                    }
                    IDM_BOARD_WAKE => sh.request_power_mode("wake"),
                    IDM_BOARD_AMBIENT => sh.request_power_mode("ambient"),
                    IDM_BOARD_BLACKOUT => sh.request_power_mode("blackout"),
                    IDM_TOGGLE_DARK_BOARD => {
                        let mut cfg = sh.cfg.lock_ok().clone();
                        cfg.board.theme = if cfg.board.theme == 1 { 0 } else { 1 };
                        save_config(&cfg);
                        let _ = ipc_request(&json!({
                            "op": "push_board_cfg",
                            "board": cfg.board,
                            "cpu_temp": cfg.cpu_temp
                        }));
                    }
                    IDM_TOGGLE_PAWNIO => {
                        let mut cfg = sh.cfg.lock_ok().clone();
                        cfg.cpu_temp = !cfg.cpu_temp;
                        save_config(&cfg);
                        let _ = ipc_request(&json!({
                            "op": "push_board_cfg",
                            "board": cfg.board,
                            "cpu_temp": cfg.cpu_temp
                        }));
                    }
                    IDM_TOGGLE_AUTOSTART => {
                        let next = !is_autostart_enabled();
                        set_autostart_enabled(next);
                    }
                    IDM_EXIT => {
                        sh.stop_flag.store(true, Ordering::Relaxed);
                        PostQuitMessage(0);
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if let Some(sh) = GLOBAL_SHARED.get() {
                if sh.stop_flag.load(Ordering::Relaxed) {
                    PostQuitMessage(0);
                    return LRESULT(0);
                }
                let conn = sh.connected.load(Ordering::Relaxed);
                let lang = resolve_app_lang(sh.cfg.lock_ok().app_lang);
                let upd = sh.app_update.lock_ok().clone();
                let mut tip = if conn {
                    let tgt = sh.active_target.lock_ok().clone();
                    format!("{} ({})", tr(lang, TextKey::TrayTipConnectedFmt), tgt)
                } else {
                    tr(lang, TextKey::TrayTipWaiting).to_string()
                };
                if upd.state == "available" && !upd.latest_version.is_empty() {
                    tip.push_str(&format!(
                        " · {} {}",
                        tr(lang, TextKey::TrayUpdateAvailableFmt),
                        upd.latest_version
                    ));
                }
                let need_update = {
                    let prev_tip = CUR_TIP.lock_ok();
                    CUR_CONN != Some(conn) || prev_tip.as_deref() != Some(tip.as_str())
                };
                if need_update {
                    let new_icon = if CUR_CONN != Some(conn) || CUR_ICON.0.is_null() {
                        build_tray_hicon(conn)
                    } else {
                        CUR_ICON
                    };
                    let mut nid = NOTIFYICONDATAW {
                        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                        hWnd: hwnd,
                        uID: 1,
                        uFlags: NIF_ICON | NIF_TIP,
                        hIcon: new_icon,
                        ..Default::default()
                    };
                    fill_tip(&mut nid.szTip, &tip);
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
                    if new_icon != CUR_ICON && !CUR_ICON.0.is_null() {
                        let _ = DestroyIcon(CUR_ICON);
                    }
                    CUR_CONN = Some(conn);
                    CUR_ICON = new_icon;
                    *CUR_TIP.lock_ok() = Some(tip);
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn run_win32_tray_loop(shared: Arc<DaemonShared>) {
    let _ = GLOBAL_SHARED.set(Arc::clone(&shared));

    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let class_name = w!("DeskPanelMP157TrayClass");

        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            Default::default(),
            class_name,
            w!("Desk Panel MP157 Background Service"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            hinst,
            None,
        ) else {
            return;
        };

        // Registra notifiche native di blocco sessione (Win+L) e accensione/spegnimento monitor
        let _ = WTSRegisterSessionNotification(hwnd.0 as isize, NOTIFY_FOR_THIS_SESSION);
        let h_pwr = RegisterPowerSettingNotification(
            hwnd.0 as isize,
            &GUID_CONSOLE_DISPLAY_STATE,
            DEVICE_NOTIFY_WINDOW_HANDLE,
        );

        let init_icon = build_tray_hicon(false);
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAYICON,
            hIcon: init_icon,
            ..Default::default()
        };
        let start_lang = resolve_app_lang(shared.cfg.lock_ok().app_lang);
        fill_tip(&mut nid.szTip, tr(start_lang, TextKey::TrayTipStarting));
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        let _ = SetTimer(hwnd, 1, 900, None);

        let mut msg = Default::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if h_pwr != 0 {
            let _ = UnregisterPowerSettingNotification(h_pwr);
        }
        let _ = WTSUnRegisterSessionNotification(hwnd.0 as isize);
        let _ = KillTimer(hwnd, 1);
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        if !init_icon.0.is_null() {
            let _ = DestroyIcon(init_icon);
        }
        shared.stop_flag.store(true, Ordering::Relaxed);
    }
}
