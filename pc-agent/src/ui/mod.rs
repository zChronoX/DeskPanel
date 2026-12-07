pub mod icons;
pub mod theme;

use crate::board_setup::{
    generate_secure_token, validate_ssh_password_tr, validate_wifi_psk_tr, validate_wifi_ssid_tr,
    WifiScanNet, WifiScanState, WifiSetupStatus,
};
use crate::config::{default_shortcuts_for_lang, AgentConfig, DaemonSnapshot, DiscoveredBoard};
use crate::daemon::ipc_request;
use crate::discovery_logic::link_kind;
use crate::gaming::GamingMetrics;
use crate::i18n::{
    accent_name, active_link_label_i18n, fmt_decimal, fmt_kbps, fmt_uptime, link_label_i18n,
    resolve_app_lang, shortcut_icon_label, sys_action_label, tr, AppLang, TextKey,
};
use crate::weather::CitySearchResult;

use eframe::egui::{
    self, Align, Color32, Layout, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2,
};
use serde_json::json;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
};

use theme::{
    apply_base_visuals, draw_board_mini_preview, font_light, font_reg, font_xlight, glass_card,
    glass_card_pad, group_row, install_app_fonts, m3_button, m3_segmented, m3_slider_i32,
    m3_switch, paint_liquid_backdrop, section_eyebrow, status_chip, thin_divider, BtnStyle,
    GlassTheme, ACCENT_DARK_RGB, ACCENT_LIGHT_RGB,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavSection {
    Overview = 0,
    Board = 1,
    Appearance = 2,
    Display = 3,
    Weather = 4,
    Actions = 5,
    Gaming = 6,
    System = 7,
}

impl NavSection {
    fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::Board,
            2 => Self::Appearance,
            3 => Self::Display,
            4 => Self::Weather,
            5 => Self::Actions,
            6 => Self::Gaming,
            7 => Self::System,
            _ => Self::Overview,
        }
    }

    const ALL: [(Self, TextKey); 8] = [
        (Self::Overview, TextKey::NavOverview),
        (Self::Board, TextKey::NavBoard),
        (Self::Appearance, TextKey::NavAppearance),
        (Self::Display, TextKey::NavDisplay),
        (Self::Weather, TextKey::NavWeather),
        (Self::Actions, TextKey::NavActions),
        (Self::Gaming, TextKey::NavGaming),
        (Self::System, TextKey::NavSystem),
    ];
}

const SYS_ACTION_KEYS: [&str; 7] = [
    "mute_master",
    "mic_mute",
    "play_pause",
    "next_track",
    "screenclip",
    "lock_pc",
    "taskmgr",
];

fn format_mins_hhmm(mins: i32) -> String {
    let m = mins.clamp(0, 23 * 60 + 59);
    format!("{:02}:{:02}", m / 60, m % 60)
}

fn parse_hhmm_mins(s: &str) -> Option<i32> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    if parts.len() != 2 {
        return None;
    }
    let h: i32 = parts[0].trim().parse().ok()?;
    let m: i32 = parts[1].trim().parse().ok()?;
    if (0..=23).contains(&h) && (0..=59).contains(&m) {
        Some(h * 60 + m)
    } else {
        None
    }
}

fn detect_windows_dark_theme() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
            .encode_utf16()
            .collect();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_READ, &mut hkey).is_err()
        {
            return false;
        }
        let val_name: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();
        let mut val: u32 = 1;
        let mut val_type = REG_DWORD;
        let mut sz = std::mem::size_of::<u32>() as u32;
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(val_name.as_ptr()),
            None,
            Some(&mut val_type),
            Some(&mut val as *mut u32 as *mut u8),
            Some(&mut sz),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        ok && val == 0
    }
}

fn make_demo_snapshot(lang: AppLang) -> DaemonSnapshot {
    let mut cfg = AgentConfig::default();
    cfg.app_lang = match lang {
        AppLang::It => 1,
        AppLang::En => 2,
    };
    cfg.shortcuts = default_shortcuts_for_lang(lang);
    cfg.city = "Acireale".into();
    cfg.city_admin1 = match lang {
        AppLang::It => "Sicilia".into(),
        AppLang::En => "Sicily".into(),
    };
    cfg.city_country = match lang {
        AppLang::It => "Italia".into(),
        AppLang::En => "Italy".into(),
    };
    cfg.city_lat = Some(37.6122);
    cfg.city_lon = Some(15.1660);
    cfg.board_target = "192.168.1.135:7777".into();
    cfg.board.night_enabled = true;
    cfg.board.lang = match lang {
        AppLang::It => 0,
        AppLang::En => 1,
    };
    cfg.normalize();

    DaemonSnapshot {
        connected: true,
        active_target: "192.168.1.135:7777".into(),
        autostart: true,
        cfg,
        discovered: vec![DiscoveredBoard {
            host: "stm32mp1-42-83-91".into(),
            ip: "192.168.1.135".into(),
            port: 7777,
            link: "lan".into(),
            alt: vec!["192.168.7.1:7777".into()],
        }],
        preview: crate::config::LivePreview {
            cpu_load: 22.0,
            cpu_temp: Some(54.0),
            cpu_power_w: Some(48.0),
            ram_used_gb: 10.9,
            ram_total_gb: 16.0,
            gpu_name: "RTX 2070".into(),
            gpu_load: Some(41),
            gpu_temp: Some(61),
            gpu_power_w: Some(120.0),
            vram_used_gb: Some(3.1),
            vram_total_gb: Some(8.0),
            net_down_kbps: 27200.0,
            net_up_kbps: 960.0,
            ping_ms: Some(35),
            weather_summary: format!("Acireale · {}°C", fmt_decimal(lang, 11.0, 1)),
            weather_city: "Acireale".into(),
            weather_temp: Some(11.0),
            gaming: GamingMetrics {
                active: true,
                rtss: true,
                name: "Cyberpunk 2077".into(),
                session_s: 4320,
                fps: 144,
                fps_avg: 139,
                fps_low1: 118,
                frametime_ms: 6.9,
                fps_win: 1,
            },
        },
        board_diag: crate::config::BoardDiag {
            valid: true,
            fw: env!("CARGO_PKG_VERSION").into(),
            os: "Buildroot 6.6.116".into(),
            cpu_pct: 9,
            soc_temp: 41.0,
            ram_used_mb: 62,
            ram_total_mb: 385,
            uptime_s: 8040,
            ip: "192.168.1.135".into(),
            iface: "wlan0".into(),
            wifi_dbm: -49,
            wifi_ip: "192.168.1.135".into(),
            ssh_enabled: false,
        },
        bundled_fw_available: true,
        bundled_fw_version: env!("CARGO_PKG_VERSION").into(),
        fw_ota: crate::config::FwOtaStatus {
            state: "idle".into(),
            pct: 0,
            message: String::new(),
        },
        wifi_scan: WifiScanState {
            scanning: false,
            state: "ok".into(),
            message: String::new(),
            nets: vec![
                WifiScanNet { ssid: "Casa-Fibra-2.4G".into(), dbm: -48, secure: true },
                WifiScanNet { ssid: "Studio-WiFi".into(), dbm: -61, secure: true },
                WifiScanNet { ssid: "Powerline-Esterno".into(), dbm: -71, secure: true },
                WifiScanNet { ssid: "Rete-Ospiti".into(), dbm: -79, secure: false },
            ],
        },
        wifi_setup: WifiSetupStatus {
            state: "idle".into(),
            ..Default::default()
        },
        ssh_setup: crate::board_setup::SshSetupStatus {
            state: "idle".into(),
            enabled: None,
            message: String::new(),
        },
        offer_setup_wizard: false,
        app_update: crate::updater::AppUpdateStatus {
            state: "up_to_date".into(),
            ..Default::default()
        },
        multi_pc: crate::config::MultiPcStatus {
            own_host: "DESKTOP-PRO".into(),
            standby: false,
            pc_count: 2,
            active_pc: "DESKTOP-PRO".into(),
            primary_pc: "DESKTOP-PRO".into(),
            other_pc: "LAPTOP-WORK".into(),
            other_pc_active: false,
            other_pc_gaming: false,
            rejected_msg: String::new(),
        },
    }
}

pub struct DesktopPanelApp {
    section: NavSection,
    dark_ui: bool,
    demo_mode: bool,
    lang_override: Option<AppLang>,
    snap: DaemonSnapshot,
    edit_cfg: AgentConfig,
    edit_autostart: bool,
    night_start_text: String,
    night_end_text: String,
    selected_sc: usize,
    city_query: String,
    city_results: Vec<CitySearchResult>,
    cpu_hist: VecDeque<f32>,
    gpu_hist: VecDeque<f32>,
    ft_hist: VecDeque<f32>,
    toast: Option<(String, Instant)>,
    last_poll: Instant,
    dump_path: Option<PathBuf>,
    dump_frames: u32,
    dump_requested: bool,

    // Procedura guidata prima configurazione (Lotto G4)
    wizard_open: bool,
    wizard_step: usize, // 0..=4 (Passi 1..=5)
    auto_wizard_triggered: bool,
    wiz_selected_ssid: String,
    wiz_selected_secure: bool,
    wiz_hidden_ssid_mode: bool,
    wiz_hidden_ssid: String,
    wiz_wifi_psk: String,
    wiz_show_wifi_psk: bool,
    wiz_token: String,
    wiz_ssh_enabled: bool,
    wiz_ssh_pw: String,
    wiz_ssh_pw_confirm: String,
    wiz_show_ssh_pw: bool,
    wiz_waiting_ssh: bool,
    wiz_local_err: String,

    // Modifica SSH dalla pagina Sistema
    sys_ssh_editor_open: bool,
    sys_ssh_pw: String,
    sys_ssh_pw_confirm: String,
    sys_show_ssh_pw: bool,
    sys_ssh_err: String,
    notify_custom_app: String,
}

impl DesktopPanelApp {
    pub fn new(
        dump_path: Option<PathBuf>,
        start_dark: bool,
        start_page: Option<usize>,
        start_wizard_step: Option<usize>,
        demo_mode: bool,
        lang_override: Option<AppLang>,
    ) -> Self {
        let mut cpu_hist = VecDeque::with_capacity(28);
        let mut gpu_hist = VecDeque::with_capacity(28);
        let mut ft_hist = VecDeque::with_capacity(28);
        for i in 0..22 {
            let s = (i as f32 * 0.45).sin();
            cpu_hist.push_back(22.0 + s * 6.0);
            gpu_hist.push_back(41.0 + (i as f32 * 0.35).cos() * 7.0);
            ft_hist.push_back(6.9 + (i as f32 * 0.5).sin() * 0.7 + if i == 14 { 2.4 } else { 0.0 });
        }

        let init_wiz_open = start_wizard_step.is_some();
        let init_wiz_idx = start_wizard_step.unwrap_or(1).clamp(1, 5) - 1;

        let mut app = Self {
            section: start_page.map(NavSection::from_index).unwrap_or(NavSection::Overview),
            dark_ui: start_dark,
            demo_mode,
            lang_override,
            snap: DaemonSnapshot::default(),
            edit_cfg: AgentConfig::default(),
            edit_autostart: false,
            night_start_text: "23:00".into(),
            night_end_text: "07:00".into(),
            selected_sc: 0,
            city_query: String::new(),
            city_results: Vec::new(),
            cpu_hist,
            gpu_hist,
            ft_hist,
            toast: None,
            last_poll: Instant::now() - Duration::from_secs(5),
            dump_path,
            dump_frames: 0,
            dump_requested: false,

            wizard_open: init_wiz_open,
            wizard_step: init_wiz_idx,
            auto_wizard_triggered: init_wiz_open,
            wiz_selected_ssid: String::new(),
            wiz_selected_secure: true,
            wiz_hidden_ssid_mode: false,
            wiz_hidden_ssid: String::new(),
            wiz_wifi_psk: String::new(),
            wiz_show_wifi_psk: false,
            wiz_token: String::new(),
            wiz_ssh_enabled: false,
            wiz_ssh_pw: String::new(),
            wiz_ssh_pw_confirm: String::new(),
            wiz_show_ssh_pw: false,
            wiz_waiting_ssh: false,
            wiz_local_err: String::new(),

            sys_ssh_editor_open: false,
            sys_ssh_pw: String::new(),
            sys_ssh_pw_confirm: String::new(),
            sys_show_ssh_pw: false,
            sys_ssh_err: String::new(),
            notify_custom_app: String::new(),
        };
        if demo_mode {
            let demo_lang = lang_override.unwrap_or_else(|| resolve_app_lang(0));
            let mut demo = make_demo_snapshot(demo_lang);
            if let Some(step) = start_wizard_step {
                // Stato dimostrativo coerente per ciascun passo della procedura guidata (nessun segreto reale)
                demo.active_target = "192.168.7.1:7777".into();
                demo.discovered = vec![DiscoveredBoard {
                    host: "stm32mp1-deskpanel".into(),
                    ip: "192.168.7.1".into(),
                    port: 7777,
                    link: "usb".into(),
                    alt: Vec::new(),
                }];
                demo.board_diag.ip = "192.168.7.1".into();
                demo.board_diag.iface = "usb0".into();
                demo.board_diag.wifi_ip = if step >= 3 { "192.168.1.135".into() } else { String::new() };
                app.wiz_selected_ssid = "Casa-Fibra-2.4G".into();
                app.wiz_selected_secure = true;
                app.wiz_token = "DP-Demo7K9mX4pQ2w".into();
                if step >= 3 {
                    demo.cfg.lan_token = app.wiz_token.clone();
                    demo.wifi_setup = WifiSetupStatus {
                        state: "connected".into(),
                        ssid: "Casa-Fibra-2.4G".into(),
                        ip: "192.168.1.135".into(),
                        reason: String::new(),
                        message: String::new(),
                    };
                }
            }
            app.edit_cfg = demo.cfg.clone();
            app.edit_autostart = demo.autostart;
            app.night_start_text = format_mins_hhmm(demo.cfg.board.night_start_min);
            app.night_end_text = format_mins_hhmm(demo.cfg.board.night_end_min);
            app.snap = demo;
            let country = match demo_lang {
                AppLang::It => "Italia",
                AppLang::En => "Italy",
            };
            let sic = match demo_lang {
                AppLang::It => "Sicilia",
                AppLang::En => "Sicily",
            };
            let lom = match demo_lang {
                AppLang::It => "Lombardia",
                AppLang::En => "Lombardy",
            };
            let mil = match demo_lang {
                AppLang::It => "Milano",
                AppLang::En => "Milan",
            };
            app.city_results = vec![
                CitySearchResult {
                    name: "Acireale".into(),
                    admin1: sic.into(),
                    country: country.into(),
                    latitude: 37.6122,
                    longitude: 15.1660,
                },
                CitySearchResult {
                    name: "Catania".into(),
                    admin1: sic.into(),
                    country: country.into(),
                    latitude: 37.5079,
                    longitude: 15.0830,
                },
                CitySearchResult {
                    name: mil.into(),
                    admin1: lom.into(),
                    country: country.into(),
                    latitude: 45.4643,
                    longitude: 9.1895,
                },
            ];
        } else {
            app.poll_daemon(true);
            if app.wizard_open {
                app.prepare_wizard_open();
            }
        }
        app
    }

    fn lang(&self) -> AppLang {
        self.lang_override
            .unwrap_or_else(|| resolve_app_lang(self.edit_cfg.app_lang))
    }

    fn prepare_wizard_open(&mut self) {
        self.wizard_open = true;
        self.wiz_local_err.clear();
        self.wiz_wifi_psk.clear();
        self.wiz_ssh_pw.clear();
        self.wiz_ssh_pw_confirm.clear();
        self.wiz_waiting_ssh = false;
        if !self.edit_cfg.lan_token.trim().is_empty() {
            self.wiz_token = self.edit_cfg.lan_token.clone();
        } else if self.demo_mode {
            self.wiz_token = "DP-Demo7K9mX4pQ2w".into();
        } else {
            self.wiz_token = generate_secure_token();
        }
        self.wiz_ssh_enabled = self.snap.board_diag.valid
            && self.snap.board_diag.os.starts_with("Buildroot")
            && self.snap.board_diag.ssh_enabled;
    }

    fn open_wizard_at_start(&mut self) {
        self.wizard_step = 0;
        self.prepare_wizard_open();
    }

    fn close_wizard(&mut self) {
        self.wizard_open = false;
        self.wiz_wifi_psk.clear();
        self.wiz_ssh_pw.clear();
        self.wiz_ssh_pw_confirm.clear();
        self.wiz_local_err.clear();
        if !self.demo_mode {
            let _ = ipc_request(&json!({"op": "dismiss_wizard"}));
        }
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn poll_daemon(&mut self, force_load_cfg: bool) {
        if self.demo_mode {
            return;
        }
        if let Some(resp) = ipc_request(&json!({"op": "get_snapshot"})) {
            if let Some(sval) = resp.get("snapshot") {
                if let Ok(snap) = serde_json::from_value::<DaemonSnapshot>(sval.clone()) {
                    if force_load_cfg {
                        self.edit_cfg = snap.cfg.clone();
                        self.edit_autostart = snap.autostart;
                        self.night_start_text = format_mins_hhmm(snap.cfg.board.night_start_min);
                        self.night_end_text = format_mins_hhmm(snap.cfg.board.night_end_min);
                    }
                    if self.cpu_hist.len() >= 28 {
                        self.cpu_hist.pop_front();
                    }
                    self.cpu_hist.push_back(snap.preview.cpu_load);
                    if let Some(gl) = snap.preview.gpu_load {
                        if self.gpu_hist.len() >= 28 {
                            self.gpu_hist.pop_front();
                        }
                        self.gpu_hist.push_back(gl as f32);
                    }
                    if snap.preview.gaming.active && snap.preview.gaming.frametime_ms > 0.0 {
                        if self.ft_hist.len() >= 28 {
                            self.ft_hist.pop_front();
                        }
                        self.ft_hist.push_back(snap.preview.gaming.frametime_ms);
                    }
                    let should_open_wiz = snap.offer_setup_wizard && !self.auto_wizard_triggered;
                    self.snap = snap;
                    if should_open_wiz {
                        self.auto_wizard_triggered = true;
                        self.open_wizard_at_start();
                    }
                    if self.wiz_waiting_ssh {
                        if self.snap.ssh_setup.state == "ok" {
                            self.wiz_waiting_ssh = false;
                            self.wiz_ssh_pw.clear();
                            self.wiz_ssh_pw_confirm.clear();
                            self.wizard_step = 4;
                        } else if self.snap.ssh_setup.state == "error"
                            || self.snap.ssh_setup.state == "unsupported"
                        {
                            self.wiz_waiting_ssh = false;
                            self.wiz_local_err = self.snap.ssh_setup.message.clone();
                        }
                    }
                }
            }
        }
    }

    fn sync_board(&mut self) {
        self.edit_cfg.normalize();
        if self.demo_mode {
            self.snap.cfg = self.edit_cfg.clone();
            return;
        }
        let _ = ipc_request(&json!({
            "op": "push_board_cfg",
            "board": self.edit_cfg.board,
        }));
    }

    fn sync_pc(&mut self) {
        self.edit_cfg.normalize();
        if self.demo_mode {
            self.snap.cfg = self.edit_cfg.clone();
            self.snap.autostart = self.edit_autostart;
            return;
        }
        let _ = ipc_request(&json!({
            "op": "update_pc_cfg",
            "autostart": self.edit_autostart,
            "cfg": self.edit_cfg,
        }));
    }

    fn render_sidebar(&mut self, ctx: &egui::Context, t: &GlassTheme) {
        let lang = self.lang();
        let panel_fill = Color32::TRANSPARENT;
        egui::SidePanel::left("dp_sidebar")
            .exact_width(228.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::none()
                    .fill(panel_fill)
                    .inner_margin(egui::Margin::same(16.0)),
            )
            .show(ctx, |ui| {
                let avail_h = ui.available_height();
                let resp = egui::Frame::none()
                    .fill(t.rail_fill)
                    .stroke(Stroke::new(1.0_f32, t.edge_border))
                    .rounding(Rounding::same(24.0))
                    .shadow(t.ambient_shadow)
                    .inner_margin(egui::Margin::symmetric(14.0, 16.0))
                    .show(ui, |ui| {
                        ui.set_min_height((avail_h - 32.0).max(200.0));
                        ui.vertical(|ui| {
                            // Brand Header
                            ui.horizontal(|ui| {
                                let (brect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                                ui.painter().rect_filled(brect, Rounding::same(11.0), t.accent);
                                icons::draw_brand_mark(
                                    ui.painter(),
                                    brect.shrink(5.0),
                                    Color32::WHITE,
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 195),
                                );
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(RichText::new("Desk Panel").font(font_reg(15.0)).color(t.ink));
                                    ui.label(
                                        RichText::new("STM32MP157F-DK2")
                                            .font(font_light(11.0))
                                            .color(t.sub),
                                    );
                                });
                            });

                            ui.add_space(16.0);

                            // 8 Voci menu con pillola attiva
                            ui.spacing_mut().item_spacing.y = 4.0;
                            for (sec, tkey) in NavSection::ALL {
                                let label = tr(lang, tkey);
                                let active = !self.wizard_open && self.section == sec;
                                let row_w = ui.available_width();
                                let (rect, r) = ui.allocate_exact_size(Vec2::new(row_w, 38.0), Sense::click());
                                if r.clicked() {
                                    if self.wizard_open {
                                        self.close_wizard();
                                    }
                                    self.section = sec;
                                }

                                if active {
                                    ui.painter().rect_filled(rect, Rounding::same(19.0), t.rail_active);
                                } else if r.hovered() {
                                    ui.painter().rect_filled(rect, Rounding::same(19.0), t.pill_track);
                                }

                                let fg = if active { t.accent } else { t.sub };
                                let txt_col = if active { t.ink } else { t.sub };
                                let icon_r = Rect::from_center_size(
                                    Pos2::new(rect.left() + 20.0, rect.center().y),
                                    Vec2::splat(17.0),
                                );
                                match sec {
                                    NavSection::Overview => icons::icon_grid(ui.painter(), icon_r, fg),
                                    NavSection::Board => icons::icon_board(ui.painter(), icon_r, fg),
                                    NavSection::Appearance => icons::icon_palette(ui.painter(), icon_r, fg),
                                    NavSection::Display => icons::icon_display(ui.painter(), icon_r, fg),
                                    NavSection::Weather => icons::icon_weather(ui.painter(), icon_r, fg),
                                    NavSection::Actions => icons::icon_bolt(ui.painter(), icon_r, fg),
                                    NavSection::Gaming => icons::icon_gamepad(ui.painter(), icon_r, fg),
                                    NavSection::System => icons::icon_chip(ui.painter(), icon_r, fg),
                                }

                                let g = ui.painter().layout_no_wrap(
                                    label.to_owned(),
                                    font_light(13.5),
                                    txt_col,
                                );
                                ui.painter().galley(
                                    Pos2::new(rect.left() + 38.0, rect.center().y - g.size().y * 0.5),
                                    g,
                                    txt_col,
                                );
                            }

                            // Footer sidebar ancorato in basso
                            ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                                let w = ui.available_width();
                                let (frect, _) = ui.allocate_exact_size(Vec2::new(w, 52.0), Sense::hover());
                                ui.painter().rect(frect, Rounding::same(16.0), t.tile_fill, t.pill_stroke());

                                let dot_col = if self.snap.connected { t.ok } else { t.warm };
                                ui.painter().circle_filled(
                                    Pos2::new(frect.left() + 14.0, frect.top() + 17.0),
                                    4.0,
                                    dot_col,
                                );
                                let st_txt = if self.snap.connected {
                                    tr(lang, TextKey::SidebarConnected)
                                } else {
                                    tr(lang, TextKey::SidebarWaiting)
                                };
                                let sg = ui.painter().layout_no_wrap(st_txt.to_owned(), font_light(12.0), t.ink);
                                ui.painter().galley(Pos2::new(frect.left() + 24.0, frect.top() + 10.0), sg, t.ink);

                                let sub_str = if self.snap.connected {
                                    let ip_clean = self.snap.active_target.split(':').next().unwrap_or("192.168.1.135");
                                    let kind_lbl = active_link_label_i18n(lang, &self.snap.board_diag.iface, ip_clean);
                                    format!("{} · {}", kind_lbl, ip_clean)
                                } else {
                                    tr(lang, TextKey::SidebarSearching).to_string()
                                };
                                let ug = ui.painter().layout_no_wrap(sub_str, font_light(11.0), t.sub);
                                ui.painter().galley(Pos2::new(frect.left() + 14.0, frect.top() + 29.0), ug, t.sub);

                                // Pulsante discreto chiaro/scuro in basso a destra della scheda stato
                                let tbtn = Rect::from_center_size(
                                    Pos2::new(frect.right() - 19.0, frect.center().y),
                                    Vec2::splat(26.0),
                                );
                                let tresp = ui.interact(tbtn, ui.id().with("sidebar_theme"), Sense::click());
                                if tresp.hovered() {
                                    ui.painter().circle_filled(tbtn.center(), 13.0, t.pill_track);
                                }
                                if self.dark_ui {
                                    icons::icon_sun(ui.painter(), tbtn.shrink(4.0), t.sub);
                                } else {
                                    icons::icon_moon(ui.painter(), tbtn.shrink(4.0), t.sub);
                                }
                                if tresp.clicked() {
                                    self.dark_ui = !self.dark_ui;
                                }
                            });
                        });
                    });
                theme::draw_specular_rim(ui.painter(), resp.response.rect, 24.0, t);
            });
    }

    fn page_header(
        &self,
        ui: &mut egui::Ui,
        t: &GlassTheme,
        title: &str,
        subtitle: &str,
        chip: Option<(Color32, String)>,
    ) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(title).font(font_xlight(26.0)).color(t.ink));
                ui.label(RichText::new(subtitle).font(font_light(13.0)).color(t.sub));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some((dot, label)) = chip {
                    status_chip(ui, t, dot, &label);
                }
                if let Some((ref msg, at)) = self.toast {
                    if at.elapsed() < Duration::from_secs(3) {
                        ui.add_space(8.0);
                        status_chip(ui, t, t.accent, msg);
                    }
                }
            });
        });
        ui.add_space(16.0);
    }

    // ==================== 0: PANORAMICA ====================
    fn view_overview(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        let lang = self.lang();
        let conn_chip = if self.snap.connected {
            let target_ip = self.snap.active_target.split(':').next().unwrap_or("");
            let link = active_link_label_i18n(lang, &self.snap.board_diag.iface, target_ip);
            Some((t.ok, format!("{}{}", tr(lang, TextKey::OverviewConnectedPrefix), link)))
        } else {
            Some((t.warm, tr(lang, TextKey::OverviewBoardNotFound).into()))
        };
        self.page_header(
            ui,
            t,
            tr(lang, TextKey::OverviewTitle),
            tr(lang, TextKey::OverviewSubtitle),
            conn_chip,
        );

        let pv = &self.snap.preview;
        ui.columns(4, |cols| {
            // Card 1: Processore
            glass_card_pad(&mut cols[0], t, egui::Margin::same(16.0), 22.0, |ui| {
                section_eyebrow(ui, t, tr(lang, TextKey::OverviewCpuEyebrow));
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("{:.0} %", pv.cpu_load))
                        .font(font_xlight(28.0))
                        .color(t.ink),
                );
                let sub = match (pv.cpu_temp, pv.cpu_power_w) {
                    (Some(ct), Some(pw)) => format!("{:.0} °C · {:.0} W", ct, pw),
                    (Some(ct), None) => format!("{:.0} °C", ct),
                    (None, Some(pw)) => format!("{:.0} W", pw),
                    (None, None) => tr(lang, TextKey::OverviewCpuTempUnavailable).into(),
                };
                ui.label(RichText::new(sub).font(font_light(12.0)).color(t.sub));
                ui.add_space(8.0);
                let (sr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::hover());
                let vals: Vec<f32> = self.cpu_hist.iter().copied().collect();
                icons::draw_sparkline(ui.painter(), sr, &vals, t.accent);
            });

            // Card 2: Scheda video
            glass_card_pad(&mut cols[1], t, egui::Margin::same(16.0), 22.0, |ui| {
                section_eyebrow(ui, t, tr(lang, TextKey::OverviewGpuEyebrow));
                ui.add_space(6.0);
                let gl = pv.gpu_load.map(|v| format!("{} %", v)).unwrap_or_else(|| "—".into());
                ui.label(RichText::new(gl).font(font_xlight(28.0)).color(t.ink));
                let gsub = if !pv.gpu_name.is_empty() {
                    let short = pv.gpu_name.replace("NVIDIA GeForce ", "");
                    match (pv.gpu_temp, pv.gpu_power_w) {
                        (Some(gt), Some(w)) => format!("{} · {} °C · {:.0} W", short, gt, w),
                        (Some(gt), None) => format!("{} · {} °C", short, gt),
                        _ => short,
                    }
                } else {
                    tr(lang, TextKey::OverviewNoGpu).into()
                };
                ui.label(RichText::new(gsub).font(font_light(11.5)).color(t.sub));
                ui.add_space(8.0);
                let (sr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::hover());
                let vals: Vec<f32> = self.gpu_hist.iter().copied().collect();
                icons::draw_sparkline(ui.painter(), sr, &vals, t.ok);
            });

            // Card 3: Memoria
            glass_card_pad(&mut cols[2], t, egui::Margin::same(16.0), 22.0, |ui| {
                section_eyebrow(ui, t, tr(lang, TextKey::OverviewMemoryEyebrow));
                ui.add_space(6.0);
                let tot = pv.ram_total_gb.max(1.0);
                ui.label(
                    RichText::new(format!("{} / {:.0} GB", fmt_decimal(lang, pv.ram_used_gb, 1), tot))
                        .font(font_xlight(26.0))
                        .color(t.ink),
                );
                let vsub = match (pv.vram_used_gb, pv.vram_total_gb) {
                    (Some(vu), Some(vt)) => format!("VRAM {} / {:.0} GB", fmt_decimal(lang, vu, 1), vt),
                    _ => tr(lang, TextKey::OverviewSystemRam).into(),
                };
                ui.label(RichText::new(vsub).font(font_light(12.0)).color(t.sub));
                ui.add_space(16.0);
                let (br, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 7.0), Sense::hover());
                ui.painter().rect_filled(br, Rounding::same(3.5), t.pill_track);
                let frac = (pv.ram_used_gb / tot).clamp(0.02, 1.0);
                ui.painter().rect_filled(
                    Rect::from_min_size(br.min, Vec2::new(br.width() * frac, 7.0)),
                    Rounding::same(3.5),
                    t.accent,
                );
                ui.add_space(5.0);
            });

            // Card 4: Rete
            glass_card_pad(&mut cols[3], t, egui::Margin::same(16.0), 22.0, |ui| {
                section_eyebrow(ui, t, tr(lang, TextKey::OverviewNetEyebrow));
                ui.add_space(6.0);
                let ptxt = pv.ping_ms.map(|p| format!("{} ms", p)).unwrap_or_else(|| "—".into());
                ui.label(RichText::new(ptxt).font(font_xlight(28.0)).color(t.ink));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (drec, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                    icons::icon_arrow_up_down(ui.painter(), drec, false, t.accent);
                    ui.label(RichText::new(fmt_kbps(lang, pv.net_down_kbps)).font(font_light(11.8)).color(t.sub));
                    ui.add_space(4.0);
                    let (urec, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                    icons::icon_arrow_up_down(ui.painter(), urec, true, t.muted);
                    ui.label(RichText::new(fmt_kbps(lang, pv.net_up_kbps)).font(font_light(11.8)).color(t.sub));
                });
                ui.add_space(10.0);
                let wx_lbl = if !pv.weather_city.is_empty() {
                    if let Some(wt) = pv.weather_temp {
                        format!("{} · {:.0} °C", pv.weather_city, wt)
                    } else {
                        pv.weather_city.clone()
                    }
                } else {
                    pv.weather_summary.clone()
                };
                ui.label(RichText::new(wx_lbl).font(font_light(12.0)).color(t.muted));
            });
        });

        ui.add_space(16.0);

        let mut pc_changed = false;
        let mut connect_to: Option<String> = None;

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, tr(lang, TextKey::OverviewConnEyebrow));
            ui.add_space(12.0);

            group_row(
                ui,
                t,
                tr(lang, TextKey::OverviewAutoDiscoverTitle),
                tr(lang, TextKey::OverviewAutoDiscoverDesc),
                true,
                |ui| {
                    pc_changed |= m3_switch(ui, t, &mut self.edit_cfg.auto_discover);
                },
            );

            // Board trovate (una voce per host, Wi-Fi + eventuale riserva USB)
            let active_ip = self.snap.active_target.split(':').next().unwrap_or("");
            if self.snap.discovered.is_empty() {
                group_row(
                    ui,
                    t,
                    tr(lang, TextKey::OverviewNoBoardsTitle),
                    tr(lang, TextKey::OverviewNoBoardsDesc),
                    true,
                    |ui| {
                        if m3_button(ui, t, tr(lang, TextKey::OverviewSearchAgain), BtnStyle::Tonal).clicked() {
                            if !self.demo_mode {
                                let _ = ipc_request(&json!({"op": "discover_now"}));
                                self.poll_daemon(false);
                            }
                            self.set_toast(tr(lang, TextKey::OverviewSearchDoneToast));
                        }
                    },
                );
            } else {
                for b in &self.snap.discovered {
                    let is_cur = b.all_addrs().iter().any(|a| {
                        a == &self.snap.active_target
                            || a.split(':').next().unwrap_or("") == active_ip
                    });
                    let mut desc = format!("{} ({})", link_label_i18n(lang, &b.link), b.ip);
                    if let Some(first_alt) = b.alt.first() {
                        let aip = first_alt.split(':').next().unwrap_or(first_alt);
                        desc.push_str(&format!(
                            " — {} {} ({})",
                            tr(lang, TextKey::OverviewAlsoAvailableVia),
                            link_label_i18n(lang, link_kind(aip)),
                            aip
                        ));
                    }
                    let tgt = format!("{}:{}", b.ip, b.port);
                    group_row(ui, t, &b.host, &desc, true, |ui| {
                        if self.snap.connected && is_cur {
                            status_chip(ui, t, t.ok, tr(lang, TextKey::OverviewChipConnected));
                        } else if m3_button(ui, t, tr(lang, TextKey::OverviewConnectBtn), BtnStyle::Tonal).clicked() {
                            connect_to = Some(tgt.clone());
                        }
                    });
                }
            }

            // Indirizzo manuale + pulsante Cerca di nuovo
            let mut apply_manual = false;
            group_row(
                ui,
                t,
                tr(lang, TextKey::OverviewManualAddrTitle),
                tr(lang, TextKey::OverviewManualAddrDesc),
                false,
                |ui| {
                    if m3_button(ui, t, tr(lang, TextKey::OverviewSearchAgain), BtnStyle::Tonal).clicked() {
                        if !self.demo_mode {
                            let _ = ipc_request(&json!({"op": "discover_now"}));
                            self.poll_daemon(false);
                        }
                        self.set_toast(tr(lang, TextKey::OverviewLanScanToast));
                    }
                    ui.add_space(6.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.edit_cfg.board_target)
                            .desired_width(175.0)
                            .hint_text("192.168.1.135:7777")
                            .margin(egui::Margin::symmetric(10.0, 6.0)),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        apply_manual = true;
                    }
                },
            );
            if apply_manual {
                self.edit_cfg.auto_discover = false;
                pc_changed = true;
            }
        });

        if let Some(tgt) = connect_to {
            self.edit_cfg.board_target = tgt;
            self.edit_cfg.auto_discover = false;
            self.sync_pc();
            self.set_toast(tr(lang, TextKey::OverviewTargetUpdatedToast));
        } else if pc_changed {
            self.sync_pc();
        }
    }

    // ==================== 1: BOARD (C6) ====================
    fn view_board(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        let lang = self.lang();
        let bd = self.snap.board_diag.clone();
        let ota = self.snap.fw_ota.clone();
        let host = self
            .snap
            .discovered
            .first()
            .map(|b| b.host.clone())
            .unwrap_or_else(|| "stm32mp1-42-83-91".into());
        let active_target = self.snap.active_target.clone();
        let connected = self.snap.connected;
        let bundled_ver = self.snap.bundled_fw_version.clone();
        let bundled_avail = self.snap.bundled_fw_available;
        let mut toast_msg: Option<&str> = None;
        let mut trigger_ota = false;

        let online_chip = if connected && bd.valid {
            Some((t.ok, fmt_uptime(lang, bd.uptime_s)))
        } else if connected {
            Some((t.ok, tr(lang, TextKey::BoardStatusConnected).into()))
        } else {
            Some((t.warm, tr(lang, TextKey::BoardStatusOffline).into()))
        };
        self.page_header(
            ui,
            t,
            tr(lang, TextKey::NavBoard),
            tr(lang, TextKey::BoardSubtitle),
            online_chip,
        );

        // Card 1: Dispositivo + Anteprima + Riavvii
        glass_card(ui, t, |ui| {
            ui.horizontal(|ui| {
                let preview_dark = match self.edit_cfg.board.theme {
                    1 => true,
                    2 => self.dark_ui,
                    _ => false,
                };
                draw_board_mini_preview(ui, 148.0, preview_dark, self.edit_cfg.board.accent);
                ui.add_space(18.0);
                ui.vertical(|ui| {
                    section_eyebrow(ui, t, tr(lang, TextKey::BoardDeviceEyebrow));
                    ui.add_space(4.0);
                    ui.label(RichText::new(&host).font(font_xlight(22.0)).color(t.ink));
                    ui.add_space(4.0);

                    let fw_str = if bd.valid && !bd.fw.is_empty() {
                        bd.fw.as_str()
                    } else {
                        "—"
                    };
                    let os_str = if bd.valid && !bd.os.is_empty() {
                        bd.os.as_str()
                    } else {
                        "OpenSTLinux"
                    };
                    let net_str = if bd.valid && bd.iface == "usb0" {
                        format!("USB · {}", bd.ip)
                    } else if bd.valid && active_link_label_i18n(lang, &bd.iface, &bd.ip) == "Ethernet" {
                        format!("Ethernet · {}", bd.ip)
                    } else if bd.valid && bd.wifi_dbm != 0 {
                        let q = if bd.wifi_dbm >= -60 {
                            tr(lang, TextKey::BoardWifiSignalGreat)
                        } else if bd.wifi_dbm >= -75 {
                            tr(lang, TextKey::BoardWifiSignalGood)
                        } else {
                            tr(lang, TextKey::BoardWifiSignalWeak)
                        };
                        format!("Wi-Fi {} GHz, {} ({} dBm)", fmt_decimal(lang, 2.4, 1), q, bd.wifi_dbm)
                    } else if !active_target.is_empty() && connected {
                        format!("TCP {}", active_target)
                    } else {
                        tr(lang, TextKey::BoardNotConnected).into()
                    };
                    ui.label(
                        RichText::new(format!("Firmware {} · {} · {}", fw_str, os_str, net_str))
                            .font(font_light(12.5))
                            .color(t.sub),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if m3_button(ui, t, tr(lang, TextKey::BoardConfigureBtn), BtnStyle::Filled).clicked() {
                            self.open_wizard_at_start();
                        }
                        if m3_button(ui, t, tr(lang, TextKey::BoardRestartPanelBtn), BtnStyle::Tonal).clicked() {
                            if !self.demo_mode {
                                let _ = ipc_request(&json!({"op": "power_ctl", "mode": "restart_panel"}));
                            }
                            toast_msg = Some(tr(lang, TextKey::BoardRestartPanelToast));
                        }
                        if m3_button(ui, t, tr(lang, TextKey::BoardRebootBoardBtn), BtnStyle::Text).clicked() {
                            if !self.demo_mode {
                                let _ = ipc_request(&json!({"op": "power_ctl", "mode": "reboot_board"}));
                            }
                            toast_msg = Some(tr(lang, TextKey::BoardRebootBoardToast));
                        }
                    });
                });
            });
        });

        ui.add_space(14.0);

        // Card 2: Striscia 4 metriche diagnostiche board
        glass_card_pad(ui, t, egui::Margin::symmetric(20.0, 16.0), 24.0, |ui| {
            ui.columns(4, |cols| {
                cols[0].vertical(|ui| {
                    ui.label(RichText::new(tr(lang, TextKey::BoardCpuLabel)).font(font_light(12.0)).color(t.sub));
                    let v = if bd.valid { format!("{} %", bd.cpu_pct) } else { "—".into() };
                    ui.label(RichText::new(v).font(font_xlight(24.0)).color(t.ink));
                });
                cols[1].vertical(|ui| {
                    ui.label(RichText::new(tr(lang, TextKey::BoardSocTempLabel)).font(font_light(12.0)).color(t.sub));
                    let v = if bd.valid && bd.soc_temp >= 0.0 {
                        format!("{:.0} °C", bd.soc_temp)
                    } else {
                        "—".into()
                    };
                    ui.label(RichText::new(v).font(font_xlight(24.0)).color(t.ink));
                });
                cols[2].vertical(|ui| {
                    ui.label(RichText::new(tr(lang, TextKey::BoardMemoryLabel)).font(font_light(12.0)).color(t.sub));
                    let v = if bd.valid && bd.ram_total_mb > 0 {
                        format!("{} / {} MB", bd.ram_used_mb, bd.ram_total_mb)
                    } else {
                        "—".into()
                    };
                    ui.label(RichText::new(v).font(font_xlight(24.0)).color(t.ink));
                });
                cols[3].vertical(|ui| {
                    ui.label(RichText::new(tr(lang, TextKey::BoardScreenLabel)).font(font_light(12.0)).color(t.sub));
                    ui.label(RichText::new("800 × 480").font(font_xlight(24.0)).color(t.ink));
                });
            });
        });

        ui.add_space(14.0);

        // Card 3: Firmware OTA
        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, "Firmware");
            ui.add_space(12.0);

            let board_fw = if bd.valid && !bd.fw.is_empty() {
                bd.fw.clone()
            } else {
                "—".into()
            };
            let up_to_date = bd.valid && board_fw == bundled_ver;
            let fw_desc = if up_to_date {
                format!("{} — {}", board_fw, tr(lang, TextKey::BoardFwSameAsApp))
            } else if bd.valid {
                format!("{} — {} {}", board_fw, tr(lang, TextKey::BoardFwAppVersion), bundled_ver)
            } else {
                format!("{} {}", tr(lang, TextKey::BoardFwAppOnPc), bundled_ver)
            };

            group_row(ui, t, tr(lang, TextKey::BoardFwInstalledTitle), &fw_desc, true, |ui| {
                if up_to_date {
                    status_chip(ui, t, t.ok, tr(lang, TextKey::BoardFwUpToDateChip));
                } else if bd.valid {
                    status_chip(ui, t, t.warm, tr(lang, TextKey::BoardFwUpdateAvailChip));
                } else {
                    status_chip(ui, t, t.muted, tr(lang, TextKey::BoardFwWaitingChip));
                }
            });

            let no_token = self.edit_cfg.lan_token.trim().is_empty();
            let ota_desc = if ota.state == "sending" || ota.state == "verifying" {
                ota.message.clone()
            } else if ota.state == "done" {
                tr(lang, TextKey::BoardFwDoneMsg).into()
            } else if ota.state == "error" {
                format!("{} {}", tr(lang, TextKey::BoardFwErrorPrefix), ota.message)
            } else if !bundled_avail {
                tr(lang, TextKey::BoardFwCompileArmHint).into()
            } else if no_token {
                tr(lang, TextKey::BoardFwNeedTokenHint).into()
            } else {
                tr(lang, TextKey::BoardFwInstallHint).into()
            };

            group_row(ui, t, tr(lang, TextKey::BoardFwInstallTitle), &ota_desc, false, |ui| {
                let busy = ota.state == "sending" || ota.state == "verifying";
                if busy {
                    status_chip(ui, t, t.accent, &format!("{} %", ota.pct));
                } else if no_token && !self.demo_mode {
                    status_chip(ui, t, t.muted, tr(lang, TextKey::BoardFwNeedTokenChip));
                } else if m3_button(ui, t, tr(lang, TextKey::BoardFwInstallBtn), BtnStyle::Tonal).clicked() {
                    if self.demo_mode {
                        toast_msg = Some(tr(lang, TextKey::BoardFwDemoToast));
                    } else {
                        trigger_ota = true;
                    }
                }
            });
        });

        if trigger_ota {
            let _ = ipc_request(&json!({"op": "install_firmware"}));
            self.poll_daemon(false);
        }

        ui.add_space(14.0);

        // Card 4: Due PC insieme (Lotto K)
        let mp = self.snap.multi_pc.clone();
        let mut new_primary: Option<String> = None;
        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, tr(lang, TextKey::BoardMultiEyebrow));
            ui.add_space(12.0);

            group_row(
                ui,
                t,
                tr(lang, TextKey::BoardMultiPrimaryTitle),
                tr(lang, TextKey::BoardMultiPrimaryDesc),
                true,
                |ui| {
                    if !mp.other_pc.is_empty() {
                        let mut pri_idx =
                            if !mp.primary_pc.is_empty() && mp.primary_pc == mp.other_pc {
                                1
                            } else {
                                0
                            };
                        if m3_segmented(
                            ui,
                            t,
                            &mut pri_idx,
                            &[
                                (0, tr(lang, TextKey::BoardMultiThisPcBtn)),
                                (1, mp.other_pc.as_str()),
                            ],
                        ) {
                            let chosen = if pri_idx == 1 {
                                mp.other_pc.clone()
                            } else {
                                mp.own_host.clone()
                            };
                            new_primary = Some(chosen);
                        }
                    } else if !mp.own_host.is_empty() && mp.primary_pc == mp.own_host {
                        status_chip(ui, t, t.accent, tr(lang, TextKey::BoardMultiThisPcBtn));
                    } else if m3_button(ui, t, tr(lang, TextKey::BoardMultiThisPcBtn), BtnStyle::Tonal)
                        .clicked()
                    {
                        new_primary = Some(mp.own_host.clone());
                    }
                },
            );

            let this_desc = if mp.own_host.is_empty() {
                tr(lang, TextKey::BoardNotConnected).to_string()
            } else {
                mp.own_host.clone()
            };
            group_row(
                ui,
                t,
                tr(lang, TextKey::BoardMultiThisPcTitle),
                &this_desc,
                true,
                |ui| {
                    if !mp.rejected_msg.is_empty() {
                        status_chip(ui, t, t.warm, tr(lang, TextKey::BoardMultiRejectedChip));
                    } else if !connected {
                        status_chip(ui, t, t.muted, tr(lang, TextKey::BoardNotConnected));
                    } else if mp.standby {
                        status_chip(ui, t, t.muted, tr(lang, TextKey::BoardMultiStandbyChip));
                    } else {
                        status_chip(ui, t, t.ok, tr(lang, TextKey::BoardMultiActiveChip));
                    }
                },
            );

            let other_desc = if !mp.other_pc.is_empty() {
                mp.other_pc.clone()
            } else {
                tr(lang, TextKey::BoardMultiOtherNone).to_string()
            };
            group_row(
                ui,
                t,
                tr(lang, TextKey::BoardMultiOtherPcTitle),
                &other_desc,
                false,
                |ui| {
                    if mp.other_pc.is_empty() {
                        status_chip(ui, t, t.muted, "1 PC");
                    } else if mp.other_pc_gaming {
                        status_chip(ui, t, t.accent, tr(lang, TextKey::BoardMultiOtherGamingChip));
                    } else if mp.other_pc_active {
                        status_chip(ui, t, t.ok, tr(lang, TextKey::BoardMultiActiveChip));
                    } else {
                        status_chip(ui, t, t.muted, tr(lang, TextKey::BoardMultiOtherStandbyChip));
                    }
                },
            );
        });

        if let Some(chosen) = new_primary {
            if self.demo_mode {
                self.snap.multi_pc.primary_pc = chosen;
            } else {
                let _ = ipc_request(&json!({"op": "set_primary_pc", "host": chosen}));
                self.poll_daemon(false);
            }
            toast_msg = Some(tr(lang, TextKey::BoardMultiPrimaryToast));
        }

        if let Some(m) = toast_msg {
            self.set_toast(m);
        }
    }

    // ==================== 2: ASPETTO ====================
    fn view_appearance(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        let lang = self.lang();
        self.page_header(
            ui,
            t,
            tr(lang, TextKey::AppearanceTitle),
            tr(lang, TextKey::AppearanceSubtitle),
            None,
        );

        let mut changed = false;
        ui.columns(2, |cols| {
            glass_card(&mut cols[0], t, |ui| {
                section_eyebrow(ui, t, tr(lang, TextKey::AppearanceThemeEyebrow));
                ui.add_space(12.0);

                group_row(
                    ui,
                    t,
                    tr(lang, TextKey::AppearanceModeTitle),
                    tr(lang, TextKey::AppearanceModeDesc),
                    true,
                    |ui| {
                        changed |= m3_segmented(
                            ui,
                            t,
                            &mut self.edit_cfg.board.theme,
                            &[
                                (0, tr(lang, TextKey::AppearanceLight)),
                                (1, tr(lang, TextKey::AppearanceDark)),
                                (2, tr(lang, TextKey::AppearanceAuto)),
                            ],
                        );
                    },
                );

                group_row(
                    ui,
                    t,
                    tr(lang, TextKey::AppearanceLangTitle),
                    tr(lang, TextKey::AppearanceLangDesc),
                    true,
                    |ui| {
                        changed |= m3_segmented(
                            ui,
                            t,
                            &mut self.edit_cfg.board.lang,
                            &[(0, "Italiano"), (1, "English")],
                        );
                    },
                );

                section_eyebrow(ui, t, tr(lang, TextKey::AppearanceAccentEyebrow));
                ui.add_space(10.0);

                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(12.0, 10.0);
                    let palette = if self.dark_ui {
                        ACCENT_DARK_RGB
                    } else {
                        ACCENT_LIGHT_RGB
                    };
                    for (idx, (r, g, b)) in palette.iter().enumerate() {
                        let active = self.edit_cfg.board.accent == idx as i32;
                        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
                        let col = Color32::from_rgb(*r, *g, *b);
                        ui.painter().circle_filled(rect.center(), 15.0, col);
                        if active {
                            ui.painter()
                                .circle_stroke(rect.center(), 18.5, Stroke::new(2.2_f32, t.ink));
                        } else if resp.hovered() {
                            ui.painter()
                                .circle_stroke(rect.center(), 18.0, Stroke::new(1.2_f32, t.sub));
                        }
                        if resp.on_hover_text(accent_name(lang, idx)).clicked() {
                            self.edit_cfg.board.accent = idx as i32;
                            changed = true;
                        }
                    }
                });
                ui.add_space(6.0);
                let acc_idx = (self.edit_cfg.board.accent.clamp(0, 5)) as usize;
                ui.label(
                    RichText::new(format!("{} {}", tr(lang, TextKey::AppearanceSelectedPrefix), accent_name(lang, acc_idx)))
                        .font(font_light(12.0))
                        .color(t.sub),
                );
            });

            glass_card(&mut cols[1], t, |ui| {
                section_eyebrow(ui, t, tr(lang, TextKey::AppearancePreviewEyebrow));
                ui.add_space(14.0);
                let prev_dark = match self.edit_cfg.board.theme {
                    1 => true,
                    2 => self.dark_ui,
                    _ => false,
                };
                let w = (ui.available_width() - 4.0).min(420.0).max(220.0);
                draw_board_mini_preview(ui, w, prev_dark, self.edit_cfg.board.accent);
                ui.add_space(12.0);
                ui.label(
                    RichText::new(tr(lang, TextKey::AppearancePreviewNote))
                        .font(font_light(12.5))
                        .color(t.sub),
                );
            });
        });

        if changed {
            self.sync_board();
        }
    }

    // ==================== 3: SCHERMO & NOTTE (C2, C4) ====================
    fn view_display(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        let lang = self.lang();
        self.page_header(
            ui,
            t,
            tr(lang, TextKey::DisplayTitle),
            tr(lang, TextKey::DisplaySubtitle),
            None,
        );

        let mut board_changed = false;
        let mut pc_changed = false;

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, tr(lang, TextKey::DisplayBrightEyebrow));
            ui.add_space(8.0);

            group_row(
                ui,
                t,
                tr(lang, TextKey::DisplayPanelBrightTitle),
                tr(lang, TextKey::DisplayPanelBrightDesc),
                true,
                |ui| {
                    ui.label(
                        RichText::new(format!("{} %", self.edit_cfg.board.brightness))
                            .font(font_light(13.5))
                            .color(t.ink),
                    );
                    board_changed |= m3_slider_i32(
                        ui,
                        t,
                        &mut self.edit_cfg.board.brightness,
                        20..=100,
                        200.0,
                    );
                },
            );

            group_row(
                ui,
                t,
                tr(lang, TextKey::DisplayFlipTitle),
                tr(lang, TextKey::DisplayFlipDesc),
                false,
                |ui| {
                    board_changed |= m3_switch(ui, t, &mut self.edit_cfg.board.flip_180);
                },
            );
        });

        ui.add_space(10.0);

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, tr(lang, TextKey::DisplayNightEyebrow));
            ui.add_space(8.0);

            group_row(
                ui,
                t,
                tr(lang, TextKey::DisplayNightEnableTitle),
                tr(lang, TextKey::DisplayNightEnableDesc),
                true,
                |ui| {
                    board_changed |= m3_switch(ui, t, &mut self.edit_cfg.board.night_enabled);
                },
            );

            group_row(
                ui,
                t,
                tr(lang, TextKey::DisplayNightScheduleTitle),
                tr(lang, TextKey::DisplayNightScheduleDesc),
                true,
                |ui| {
                    let r_end = ui.add(
                        egui::TextEdit::singleline(&mut self.night_end_text)
                            .desired_width(68.0)
                            .margin(egui::Margin::symmetric(8.0, 5.0)),
                    );
                    ui.label(RichText::new("->").font(font_light(13.0)).color(t.sub));
                    let r_start = ui.add(
                        egui::TextEdit::singleline(&mut self.night_start_text)
                            .desired_width(68.0)
                            .margin(egui::Margin::symmetric(8.0, 5.0)),
                    );
                    if (r_start.lost_focus() || r_end.lost_focus())
                        || ui.input(|i| i.key_pressed(egui::Key::Enter))
                    {
                        let mut updated = false;
                        if let Some(m) = parse_hhmm_mins(&self.night_start_text) {
                            if self.edit_cfg.board.night_start_min != m {
                                self.edit_cfg.board.night_start_min = m;
                                updated = true;
                            }
                        }
                        if let Some(m) = parse_hhmm_mins(&self.night_end_text) {
                            if self.edit_cfg.board.night_end_min != m {
                                self.edit_cfg.board.night_end_min = m;
                                updated = true;
                            }
                        }
                        if updated {
                            board_changed = true;
                        }
                    }
                },
            );

            group_row(
                ui,
                t,
                tr(lang, TextKey::DisplayNightBrightTitle),
                tr(lang, TextKey::DisplayNightBrightDesc),
                false,
                |ui| {
                    ui.label(
                        RichText::new(format!("{} %", self.edit_cfg.board.night_brightness))
                            .font(font_light(13.5))
                            .color(t.ink),
                    );
                    board_changed |= m3_slider_i32(
                        ui,
                        t,
                        &mut self.edit_cfg.board.night_brightness,
                        10..=80,
                        180.0,
                    );
                },
            );
        });

        ui.add_space(10.0);

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, tr(lang, TextKey::DisplayStandbyEyebrow));
            ui.add_space(8.0);

            group_row(
                ui,
                t,
                tr(lang, TextKey::DisplayAutoAmbTitle),
                tr(lang, TextKey::DisplayAutoAmbDesc),
                true,
                |ui| {
                    board_changed |= m3_segmented(
                        ui,
                        t,
                        &mut self.edit_cfg.board.auto_ambient,
                        &[
                            (0, tr(lang, TextKey::DisplayAmbNever)),
                            (1, tr(lang, TextKey::DisplayAmb5m)),
                            (2, tr(lang, TextKey::DisplayAmb15m)),
                            (3, tr(lang, TextKey::DisplayAmbNoPc)),
                        ],
                    );
                },
            );

            group_row(
                ui,
                t,
                tr(lang, TextKey::DisplayLockSyncTitle),
                tr(lang, TextKey::DisplayLockSyncDesc),
                true,
                |ui| {
                    pc_changed |= m3_segmented(
                        ui,
                        t,
                        &mut self.edit_cfg.pc_power_sync,
                        &[
                            (0, tr(lang, TextKey::DisplaySyncNothing)),
                            (1, tr(lang, TextKey::DisplaySyncClock)),
                            (2, tr(lang, TextKey::DisplaySyncOff)),
                        ],
                    );
                },
            );

            let mut u1 = if self.edit_cfg.board.user1_mic { 1 } else { 0 };
            group_row(
                ui,
                t,
                tr(lang, TextKey::DisplayUser1Title),
                tr(lang, TextKey::DisplayUser1Desc),
                false,
                |ui| {
                    if m3_segmented(
                        ui,
                        t,
                        &mut u1,
                        &[
                            (0, tr(lang, TextKey::DisplayUser1Master)),
                            (1, tr(lang, TextKey::DisplayUser1Mic)),
                        ],
                    ) {
                        self.edit_cfg.board.user1_mic = u1 == 1;
                        board_changed = true;
                    }
                },
            );
        });

        if board_changed {
            self.sync_board();
        }
        if pc_changed {
            self.sync_pc();
        }
    }

    // ==================== 4: METEO ====================
    fn view_weather(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        let lang = self.lang();
        self.page_header(
            ui,
            t,
            tr(lang, TextKey::WeatherTitle),
            tr(lang, TextKey::WeatherSubtitle),
            None,
        );

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, tr(lang, TextKey::WeatherActiveEyebrow));
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                let (irec, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                ui.painter().rect_filled(irec, Rounding::same(14.0), t.accent_soft);
                icons::icon_weather(ui.painter(), irec.shrink(8.0), t.accent);
                ui.add_space(10.0);

                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&self.edit_cfg.city)
                            .font(font_xlight(22.0))
                            .color(t.ink),
                    );
                    let mut loc_sub = [self.edit_cfg.city_admin1.as_str(), self.edit_cfg.city_country.as_str()]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(", ");
                    if let (Some(la), Some(lo)) = (self.edit_cfg.city_lat, self.edit_cfg.city_lon) {
                        if !loc_sub.is_empty() {
                            loc_sub.push_str(&format!(
                                " · {}°, {}°",
                                fmt_decimal(lang, la as f32, 2),
                                fmt_decimal(lang, lo as f32, 2)
                            ));
                        } else {
                            loc_sub = format!(
                                "{}°, {}°",
                                fmt_decimal(lang, la as f32, 2),
                                fmt_decimal(lang, lo as f32, 2)
                            );
                        }
                    }
                    if loc_sub.is_empty() {
                        loc_sub = tr(lang, TextKey::WeatherCoordsAuto).into();
                    }
                    ui.label(RichText::new(loc_sub).font(font_light(12.5)).color(t.sub));
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let temp_txt = self
                        .snap
                        .preview
                        .weather_temp
                        .map(|v| format!("{:.0} °C", v))
                        .unwrap_or_else(|| "—".into());
                    ui.label(RichText::new(temp_txt).font(font_xlight(30.0)).color(t.ink));
                });
            });
        });

        ui.add_space(14.0);

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, tr(lang, TextKey::WeatherChangeEyebrow));
            ui.add_space(12.0);

            let mut do_search = false;
            ui.horizontal(|ui| {
                let (lrec, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                icons::icon_search(ui.painter(), lrec, t.sub);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.city_query)
                        .hint_text(tr(lang, TextKey::WeatherSearchHint))
                        .desired_width((ui.available_width() - 120.0).max(200.0))
                        .margin(egui::Margin::symmetric(12.0, 8.0)),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    do_search = true;
                }
                if m3_button(ui, t, tr(lang, TextKey::WeatherSearchBtn), BtnStyle::Tonal).clicked() {
                    do_search = true;
                }
            });

            if do_search && !self.city_query.trim().is_empty() && !self.demo_mode {
                if let Some(resp) = ipc_request(&json!({
                    "op": "search_city",
                    "q": self.city_query.trim(),
                })) {
                    if let Some(res) = resp.get("results") {
                        if let Ok(list) = serde_json::from_value::<Vec<CitySearchResult>>(res.clone()) {
                            self.city_results = list;
                        }
                    }
                }
            }

            if !self.city_results.is_empty() {
                ui.add_space(8.0);
                let mut picked: Option<CitySearchResult> = None;
                let total = self.city_results.len().min(6);
                for (i, c) in self.city_results.iter().take(6).enumerate() {
                    let lat_s = fmt_decimal(lang, c.latitude as f32, 2);
                    let lon_s = fmt_decimal(lang, c.longitude as f32, 2);
                    let desc = if c.admin1.is_empty() {
                        format!("{} ({}°, {}°)", c.country, lat_s, lon_s)
                    } else {
                        format!("{}, {} ({}°, {}°)", c.admin1, c.country, lat_s, lon_s)
                    };
                    let is_cur = c.name.eq_ignore_ascii_case(&self.edit_cfg.city)
                        && self
                            .edit_cfg
                            .city_lat
                            .map(|la| (la - c.latitude).abs() < 0.05)
                            .unwrap_or(false);
                    group_row(ui, t, &c.name, &desc, i + 1 < total, |ui| {
                        if is_cur {
                            status_chip(ui, t, t.ok, tr(lang, TextKey::WeatherActiveChip));
                        } else if m3_button(ui, t, tr(lang, TextKey::WeatherPickBtn), BtnStyle::Tonal).clicked() {
                            picked = Some(c.clone());
                        }
                    });
                }
                if let Some(c) = picked {
                    self.edit_cfg.set_city_from(&c);
                    self.sync_pc();
                    self.set_toast(format!("{} {}", tr(lang, TextKey::WeatherSetToastPrefix), c.name));
                }
            }

            ui.add_space(10.0);
            ui.label(
                RichText::new(tr(lang, TextKey::WeatherCoordsNote))
                    .font(font_light(12.0))
                    .color(t.muted),
            );
        });
    }

    // ==================== 5: AZIONI (SHORTCUTS 4x2 + ICONA PICKER) ====================
    fn view_actions(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        let lang = self.lang();
        self.page_header(
            ui,
            t,
            tr(lang, TextKey::ActionsTitle),
            tr(lang, TextKey::ActionsSubtitle),
            None,
        );

        let mut do_save = false;
        let mut test_id: Option<String> = None;
        let snap_cfg = self.edit_cfg.clone();

        ui.columns(2, |cols| {
            // Colonna sinistra: griglia 4x2 selezionabile
            glass_card(&mut cols[0], t, |ui| {
                section_eyebrow(ui, t, tr(lang, TextKey::ActionsBoardTilesEyebrow));
                ui.add_space(12.0);
                let col_w = ((ui.available_width() - 10.0) * 0.5).max(110.0);

                for row in 0..4 {
                    ui.horizontal(|ui| {
                        for col in 0..2 {
                            let idx = row * 2 + col;
                            if let Some(sc) = self.edit_cfg.shortcuts.get(idx) {
                                let selected = self.selected_sc == idx;
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::new(col_w, 72.0), Sense::click());
                                if resp.clicked() {
                                    self.selected_sc = idx;
                                }
                                let fill = if selected { t.accent_soft } else { t.tile_fill };
                                let stroke = if selected {
                                    Stroke::new(1.8_f32, t.accent)
                                } else {
                                    t.pill_stroke()
                                };
                                ui.painter().rect(rect, Rounding::same(18.0), fill, stroke);

                                let icon_r = Rect::from_min_size(
                                    Pos2::new(rect.left() + 12.0, rect.top() + 12.0),
                                    Vec2::splat(20.0),
                                );
                                icons::draw_shortcut_icon(
                                    ui.painter(),
                                    icon_r,
                                    &sc.icon,
                                    if selected { t.accent } else { t.ink },
                                );

                                let tg = ui.painter().layout(
                                    sc.title.clone(),
                                    font_light(13.0),
                                    t.ink,
                                    col_w - 24.0,
                                );
                                ui.painter().galley(
                                    Pos2::new(rect.left() + 12.0, rect.bottom() - 28.0),
                                    tg,
                                    t.ink,
                                );
                            }
                            if col == 0 {
                                ui.add_space(10.0);
                            }
                        }
                    });
                    if row < 3 {
                        ui.add_space(10.0);
                    }
                }
            });

            // Colonna destra: editor Tessera N
            let sel_idx = self.selected_sc.min(self.edit_cfg.shortcuts.len().saturating_sub(1));
            glass_card(&mut cols[1], t, |ui| {
                section_eyebrow(ui, t, &format!("{} {}", tr(lang, TextKey::ActionsTilePrefix), sel_idx + 1));
                ui.add_space(12.0);

                if let Some(sc) = self.edit_cfg.shortcuts.get_mut(sel_idx) {
                    group_row(ui, t, tr(lang, TextKey::ActionsLabelTitle), "", true, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut sc.title)
                                .desired_width(180.0)
                                .margin(egui::Margin::symmetric(10.0, 6.0)),
                        );
                    });

                    ui.label(RichText::new(tr(lang, TextKey::ActionsIconTitle)).font(font_light(13.5)).color(t.ink));
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                        for iname in icons::SHORTCUT_ICON_NAMES {
                            let active = sc.icon == iname;
                            let (ir, resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                            ui.painter().rect(
                                ir,
                                Rounding::same(10.0),
                                if active { t.accent_soft } else { t.tile_fill },
                                if active {
                                    Stroke::new(1.5_f32, t.accent)
                                } else {
                                    Stroke::new(1.0_f32, t.divider)
                                },
                            );
                            icons::draw_shortcut_icon(
                                ui.painter(),
                                ir.shrink(4.0),
                                iname,
                                if active { t.accent } else { t.sub },
                            );
                            if resp.on_hover_text(shortcut_icon_label(lang, iname)).clicked() {
                                sc.icon = iname.to_string();
                            }
                        }
                    });

                    thin_divider(ui, t);

                    let mut kind_idx = match sc.kind.as_str() {
                        "sys" => 2,
                        "app" => 1,
                        _ => 0,
                    };
                    group_row(ui, t, tr(lang, TextKey::ActionsTypeTitle), "", true, |ui| {
                        if m3_segmented(
                            ui,
                            t,
                            &mut kind_idx,
                            &[
                                (0, tr(lang, TextKey::ActionsKindWebsite)),
                                (1, tr(lang, TextKey::ActionsKindApp)),
                                (2, tr(lang, TextKey::ActionsKindSystem)),
                            ],
                        ) {
                            match kind_idx {
                                1 => {
                                    sc.kind = "app".into();
                                    sc.sub = "App".into();
                                }
                                2 => {
                                    sc.kind = "sys".into();
                                    sc.sub = tr(lang, TextKey::ActionsKindSystem).into();
                                    if !SYS_ACTION_KEYS.iter().any(|k| *k == sc.target) {
                                        sc.target = "mic_mute".into();
                                    }
                                }
                                _ => {
                                    sc.kind = "url".into();
                                    sc.sub = "Chrome".into();
                                }
                            }
                        }
                    });

                    let dest_lbl = match sc.kind.as_str() {
                        "sys" => tr(lang, TextKey::ActionsDestSystem),
                        "app" => tr(lang, TextKey::ActionsDestApp),
                        _ => tr(lang, TextKey::ActionsDestUrl),
                    };
                    group_row(ui, t, dest_lbl, "", false, |ui| {
                        if sc.kind == "sys" {
                            let cur_lbl = sys_action_label(lang, &sc.target);
                            egui::ComboBox::from_id_salt("sc_sys_picker")
                                .width(205.0)
                                .selected_text(cur_lbl)
                                .show_ui(ui, |ui| {
                                    for k in SYS_ACTION_KEYS {
                                        ui.selectable_value(&mut sc.target, (*k).into(), sys_action_label(lang, k));
                                    }
                                });
                        } else {
                            ui.add(
                                egui::TextEdit::singleline(&mut sc.target)
                                    .hint_text(if sc.kind == "url" { "https://..." } else { "C:\\..." })
                                    .desired_width(210.0)
                                    .margin(egui::Margin::symmetric(10.0, 6.0)),
                            );
                        }
                    });

                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if m3_button(ui, t, tr(lang, TextKey::ActionsSaveBtn), BtnStyle::Filled).clicked() {
                                do_save = true;
                            }
                            ui.add_space(6.0);
                            if m3_button(ui, t, tr(lang, TextKey::ActionsTestPcBtn), BtnStyle::Text).clicked() {
                                test_id = Some(sc.id.clone());
                            }
                        });
                    });
                }
            });
        });

        if let Some(id) = test_id {
            if !self.demo_mode {
                let _ = ipc_request(&json!({
                    "op": "test_shortcut",
                    "id": id,
                    "cfg": snap_cfg,
                }));
            }
            self.set_toast(tr(lang, TextKey::ActionsTestedToast));
        }
        if do_save {
            self.sync_pc();
            self.set_toast(tr(lang, TextKey::ActionsSavedToast));
        }
    }

    // ==================== 6: GAMING (C1) ====================
    fn view_gaming(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        let lang = self.lang();
        let gm = &self.snap.preview.gaming;
        let rtss_chip = if gm.rtss {
            Some((t.ok, tr(lang, TextKey::GamingRtssActive).into()))
        } else {
            Some((t.warm, tr(lang, TextKey::GamingRtssMissing).into()))
        };
        self.page_header(
            ui,
            t,
            tr(lang, TextKey::GamingTitle),
            tr(lang, TextKey::GamingSubtitle),
            rtss_chip,
        );

        let mut board_changed = false;
        ui.columns(2, |cols| {
            glass_card(&mut cols[0], t, |ui| {
                section_eyebrow(ui, t, tr(lang, TextKey::GamingCardEyebrow));
                ui.add_space(12.0);

                group_row(
                    ui,
                    t,
                    tr(lang, TextKey::GamingAutoOpenTitle),
                    tr(lang, TextKey::GamingAutoOpenDesc),
                    true,
                    |ui| {
                        board_changed |= m3_switch(ui, t, &mut self.edit_cfg.board.gaming_auto_open);
                    },
                );

                group_row(
                    ui,
                    t,
                    tr(lang, TextKey::GamingFullBrightTitle),
                    tr(lang, TextKey::GamingFullBrightDesc),
                    true,
                    |ui| {
                        board_changed |=
                            m3_switch(ui, t, &mut self.edit_cfg.board.gaming_full_bright);
                    },
                );

                group_row(
                    ui,
                    t,
                    tr(lang, TextKey::GamingFpsWinTitle),
                    tr(lang, TextKey::GamingFpsWinDesc),
                    true,
                    |ui| {
                        board_changed |= m3_segmented(
                            ui,
                            t,
                            &mut self.edit_cfg.board.gaming_fps_window,
                            &[
                                (0, "5 s"),
                                (1, "30 s"),
                                (2, tr(lang, TextKey::GamingWinSession)),
                            ],
                        );
                    },
                );

                group_row(
                    ui,
                    t,
                    tr(lang, TextKey::GamingSummaryTitle),
                    tr(lang, TextKey::GamingSummaryDesc),
                    true,
                    |ui| {
                        board_changed |= m3_switch(ui, t, &mut self.edit_cfg.board.gaming_summary);
                    },
                );

                ui.label(
                    RichText::new(tr(lang, TextKey::GamingRtssNote))
                        .font(font_light(12.0))
                        .color(t.muted),
                );
            });

            glass_card(&mut cols[1], t, |ui| {
                section_eyebrow(ui, t, tr(lang, TextKey::GamingNowEyebrow));
                ui.add_space(12.0);

                if gm.active {
                    let fps_str = if gm.rtss && gm.fps > 0 {
                        format!("{} FPS · 1% low {}", gm.fps, gm.fps_low1)
                    } else {
                        tr(lang, TextKey::GamingActiveFallback).into()
                    };
                    ui.label(RichText::new(fps_str).font(font_xlight(28.0)).color(t.ink));
                    let mins = gm.session_s / 60;
                    let dur_str = if mins >= 60 {
                        format!("{} {} h {} min", tr(lang, TextKey::GamingDurFor), mins / 60, mins % 60)
                    } else {
                        format!("{} {} min", tr(lang, TextKey::GamingDurFor), mins.max(1))
                    };
                    ui.label(
                        RichText::new(format!("{} · {}", gm.name, dur_str))
                            .font(font_light(13.0))
                            .color(t.sub),
                    );
                    ui.add_space(16.0);
                    let (sr, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 92.0),
                        Sense::hover(),
                    );
                    let chart_bg = if t.dark {
                        Color32::from_rgba_unmultiplied(9, 18, 31, 165)
                    } else {
                        t.tile_fill
                    };
                    ui.painter().rect(
                        sr,
                        Rounding::same(14.0),
                        chart_bg,
                        Stroke::new(1.0_f32, t.divider),
                    );
                    let fts: Vec<f32> = self.ft_hist.iter().copied().collect();
                    icons::draw_sparkline(ui.painter(), sr.shrink(8.0), &fts, t.accent);
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        let ft_txt = if gm.frametime_ms > 0.0 {
                            format!("Frametime {} ms", fmt_decimal(lang, gm.frametime_ms, 1))
                        } else {
                            tr(lang, TextKey::GamingRtssNotActive).into()
                        };
                        ui.label(RichText::new(ft_txt).font(font_light(13.0)).color(t.ink));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if gm.fps_avg > 0 {
                                ui.label(
                                    RichText::new(format!("{} {} fps", tr(lang, TextKey::GamingAvgPrefix), gm.fps_avg))
                                        .font(font_light(12.5))
                                        .color(t.sub),
                                );
                            }
                        });
                    });
                } else {
                    ui.add_space(32.0);
                    ui.label(
                        RichText::new(tr(lang, TextKey::GamingNoGameTitle))
                            .font(font_light(16.0))
                            .color(t.ink),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr(lang, TextKey::GamingNoGameDesc))
                            .font(font_light(12.5))
                            .color(t.sub),
                    );
                    ui.add_space(36.0);
                }
            });
        });

        if board_changed {
            self.sync_board();
        }
    }

    // ==================== 7: SISTEMA ====================
    fn view_system(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        let lang = self.lang();
        self.page_header(
            ui,
            t,
            tr(lang, TextKey::SystemTitle),
            tr(lang, TextKey::SystemSubtitle),
            None,
        );

        let mut board_changed = false;
        let mut pc_changed = false;

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, tr(lang, TextKey::SystemSensorsEyebrow));
            ui.add_space(12.0);

            let half_s = format!("{} s", fmt_decimal(lang, 0.5, 1));
            group_row(
                ui,
                t,
                tr(lang, TextKey::SystemIntervalTitle),
                tr(lang, TextKey::SystemIntervalDesc),
                true,
                |ui| {
                    board_changed |= m3_segmented(
                        ui,
                        t,
                        &mut self.edit_cfg.board.interval_idx,
                        &[(0, half_s.as_str()), (1, "1 s"), (2, "2 s")],
                    );
                },
            );

            group_row(
                ui,
                t,
                tr(lang, TextKey::SystemWarnTempTitle),
                tr(lang, TextKey::SystemWarnTempDesc),
                true,
                |ui| {
                    board_changed |= m3_segmented(
                        ui,
                        t,
                        &mut self.edit_cfg.board.warn_temp_c,
                        &[(75, "75 °C"), (80, "80 °C"), (85, "85 °C")],
                    );
                },
            );

            let has_ab =
                self.snap.preview.cpu_temp.is_some() || self.snap.preview.cpu_power_w.is_some();
            group_row(
                ui,
                t,
                tr(lang, TextKey::SystemCpuSensorsTitle),
                tr(
                    lang,
                    if has_ab {
                        TextKey::SystemCpuSensorsActiveDesc
                    } else {
                        TextKey::SystemCpuSensorsOffDesc
                    },
                ),
                false,
                |ui| {
                    status_chip(
                        ui,
                        t,
                        if has_ab { t.ok } else { t.muted },
                        tr(
                            lang,
                            if has_ab {
                                TextKey::SystemCpuSensorsActiveChip
                            } else {
                                TextKey::SystemCpuSensorsOffChip
                            },
                        ),
                    );
                },
            );
        });

        ui.add_space(14.0);

        let upd = self.snap.app_update.clone();
        let mut do_check_upd = false;
        let mut do_install_upd = false;
        let mut do_open_rel = false;
        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, tr(lang, TextKey::SystemAppUpdatesEyebrow));
            ui.add_space(12.0);

            group_row(
                ui,
                t,
                tr(lang, TextKey::SystemAppLangTitle),
                tr(lang, TextKey::SystemAppLangDesc),
                true,
                |ui| {
                    pc_changed |= m3_segmented(
                        ui,
                        t,
                        &mut self.edit_cfg.app_lang,
                        &[
                            (0, tr(lang, TextKey::SystemLangAuto)),
                            (1, "Italiano"),
                            (2, "English"),
                        ],
                    );
                },
            );

            group_row(
                ui,
                t,
                tr(lang, TextKey::SystemCheckUpdatesTitle),
                tr(lang, TextKey::SystemCheckUpdatesDesc),
                true,
                |ui| {
                    if m3_button(ui, t, tr(lang, TextKey::SystemCheckNowBtn), BtnStyle::Tonal).clicked()
                    {
                        do_check_upd = true;
                    }
                    ui.add_space(6.0);
                    pc_changed |= m3_switch(ui, t, &mut self.edit_cfg.auto_check_updates);
                },
            );

            let upd_desc = match upd.state.as_str() {
                "checking" => tr(lang, TextKey::SystemUpdateChecking).to_string(),
                "downloading" => tr(lang, TextKey::SystemUpdateDownloading).to_string(),
                "installing" => tr(lang, TextKey::SystemUpdateInstalling).to_string(),
                "available" => {
                    if upd.can_auto_install {
                        format!(
                            "{} v{} (v{}).",
                            tr(lang, TextKey::SystemUpdateAvailablePrefix),
                            upd.latest_version,
                            env!("CARGO_PKG_VERSION")
                        )
                    } else {
                        format!(
                            "{} v{} — {}",
                            tr(lang, TextKey::SystemUpdateAvailablePrefix),
                            upd.latest_version,
                            tr(lang, TextKey::SystemUpdateDigestUnavailable)
                        )
                    }
                }
                "error" => match upd.error_code.as_str() {
                    "rate_limited" => tr(lang, TextKey::SystemUpdateRateLimited).to_string(),
                    "digest_mismatch" => tr(lang, TextKey::SystemUpdateDigestMismatch).to_string(),
                    "digest_missing" => tr(lang, TextKey::SystemUpdateDigestUnavailable).to_string(),
                    "download_failed" => tr(lang, TextKey::SystemUpdateDownloadErr).to_string(),
                    "launch_failed" => tr(lang, TextKey::SystemUpdateLaunchErr).to_string(),
                    _ => tr(lang, TextKey::SystemUpdateNetworkErr).to_string(),
                },
                _ => tr(lang, TextKey::SystemUpdateUpToDate).to_string(),
            };

            group_row(
                ui,
                t,
                tr(lang, TextKey::SystemUpdateStateTitle),
                &upd_desc,
                true,
                |ui| {
                    if upd.state == "available" {
                        if upd.can_auto_install {
                            if m3_button(ui, t, tr(lang, TextKey::SystemUpdateInstallBtn), BtnStyle::Filled)
                                .clicked()
                            {
                                do_install_upd = true;
                            }
                            if m3_button(
                                ui,
                                t,
                                tr(lang, TextKey::SystemUpdateReleasePageBtn),
                                BtnStyle::Text,
                            )
                            .clicked()
                            {
                                do_open_rel = true;
                            }
                        } else if m3_button(
                            ui,
                            t,
                            tr(lang, TextKey::SystemUpdateOpenReleaseBtn),
                            BtnStyle::Tonal,
                        )
                        .clicked()
                        {
                            do_open_rel = true;
                        }
                    } else if upd.state == "checking" || upd.state == "downloading" {
                        status_chip(
                            ui,
                            t,
                            t.accent,
                            if upd.state == "checking" { "…" } else { "SHA-256" },
                        );
                    } else if upd.state == "error" && !upd.html_url.is_empty() {
                        if m3_button(
                            ui,
                            t,
                            tr(lang, TextKey::SystemUpdateOpenReleaseBtn),
                            BtnStyle::Tonal,
                        )
                        .clicked()
                        {
                            do_open_rel = true;
                        }
                    } else {
                        status_chip(ui, t, t.ok, &format!("v{}", env!("CARGO_PKG_VERSION")));
                    }
                },
            );

            if upd.state == "available" && !upd.notes.is_empty() {
                ui.add_space(2.0);
                ui.label(RichText::new(&upd.notes).font(font_light(12.0)).color(t.sub));
                ui.add_space(6.0);
            }

            group_row(
                ui,
                t,
                tr(lang, TextKey::SystemAutoUpdateBoardTitle),
                tr(lang, TextKey::SystemAutoUpdateBoardDesc),
                false,
                |ui| {
                    pc_changed |= m3_switch(ui, t, &mut self.edit_cfg.auto_update_board);
                },
            );
        });

        if do_check_upd {
            if self.demo_mode {
                self.snap.app_update.state = "up_to_date".into();
            } else {
                let _ = ipc_request(&json!({"op": "check_updates_now"}));
                self.poll_daemon(false);
            }
        }
        if do_install_upd && !self.demo_mode {
            let _ = ipc_request(&json!({"op": "install_update"}));
            self.poll_daemon(false);
        }
        if do_open_rel && !self.demo_mode {
            let _ = ipc_request(&json!({"op": "open_release_page"}));
        }

        ui.add_space(14.0);

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, tr(lang, TextKey::SystemStartupSecEyebrow));
            ui.add_space(12.0);

            group_row(
                ui,
                t,
                tr(lang, TextKey::SystemAutostartTitle),
                tr(lang, TextKey::SystemAutostartDesc),
                true,
                |ui| {
                    pc_changed |= m3_switch(ui, t, &mut self.edit_autostart);
                },
            );

            let mut gen_tok = false;
            let mut copy_tok = false;
            let mut apply_tok = false;
            group_row(
                ui,
                t,
                tr(lang, TextKey::SystemTokenTitle),
                tr(lang, TextKey::SystemTokenDesc),
                true,
                |ui| {
                    if m3_button(ui, t, tr(lang, TextKey::SystemGenBtn), BtnStyle::Tonal).clicked() {
                        gen_tok = true;
                    }
                    if !self.edit_cfg.lan_token.trim().is_empty()
                        && m3_button(ui, t, tr(lang, TextKey::SystemCopyBtn), BtnStyle::Text).clicked()
                    {
                        copy_tok = true;
                    }
                    ui.add_space(4.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.edit_cfg.lan_token)
                            .hint_text(tr(lang, TextKey::SystemTokenHint))
                            .desired_width(155.0)
                            .margin(egui::Margin::symmetric(10.0, 6.0)),
                    );
                    if resp.lost_focus() {
                        apply_tok = true;
                    }
                },
            );
            if gen_tok {
                self.edit_cfg.lan_token = generate_secure_token();
                pc_changed = true;
            }
            if copy_tok {
                ui.ctx().copy_text(self.edit_cfg.lan_token.clone());
                self.set_toast(tr(lang, TextKey::SystemTokenCopiedToast));
            }
            if apply_tok {
                pc_changed = true;
            }

            // Riga Accesso SSH (G4)
            let is_openst = self.snap.board_diag.valid
                && self.snap.board_diag.os.starts_with("OpenSTLinux");
            let ssh_on = self.snap.board_diag.valid && self.snap.board_diag.ssh_enabled;
            let ssh_desc = if is_openst {
                tr(lang, TextKey::SystemSshOpenstDesc).to_string()
            } else if self.snap.ssh_setup.state == "error"
                && !self.snap.ssh_setup.message.is_empty()
            {
                format!("{} {}", tr(lang, TextKey::BoardFwErrorPrefix), self.snap.ssh_setup.message)
            } else {
                tr(lang, TextKey::SystemSshDefaultDesc).to_string()
            };

            let mut disable_ssh_now = false;
            let mut open_ssh_editor = false;
            group_row(
                ui,
                t,
                tr(lang, TextKey::SystemSshTitle),
                &ssh_desc,
                true,
                |ui| {
                    if !self.snap.connected && !self.demo_mode {
                        status_chip(ui, t, t.muted, tr(lang, TextKey::SystemSshDisabledChip));
                    } else if is_openst {
                        status_chip(ui, t, t.ok, tr(lang, TextKey::SystemSshAlwaysOnChip));
                    } else if ssh_on {
                        if m3_button(ui, t, tr(lang, TextKey::SystemSshDisableBtn), BtnStyle::Tonal).clicked() {
                            disable_ssh_now = true;
                        }
                        if m3_button(ui, t, tr(lang, TextKey::SystemSshPasswordBtn), BtnStyle::Text).clicked() {
                            open_ssh_editor = true;
                        }
                        status_chip(ui, t, t.ok, tr(lang, TextKey::SystemSshActiveChip));
                    } else {
                        if m3_button(ui, t, tr(lang, TextKey::SystemSshEnableBtn), BtnStyle::Tonal).clicked() {
                            open_ssh_editor = true;
                        }
                        status_chip(ui, t, t.muted, tr(lang, TextKey::SystemSshOffChip));
                    }
                },
            );
            if open_ssh_editor {
                self.sys_ssh_editor_open = true;
                self.sys_ssh_pw.clear();
                self.sys_ssh_pw_confirm.clear();
                self.sys_ssh_err.clear();
            }
            if disable_ssh_now {
                self.sys_ssh_editor_open = false;
                if self.demo_mode {
                    self.snap.board_diag.ssh_enabled = false;
                } else {
                    let _ = ipc_request(&json!({"op": "set_ssh", "enabled": false}));
                    self.poll_daemon(false);
                }
                self.set_toast(tr(lang, TextKey::SystemSshOffToast));
            }

            if self.sys_ssh_editor_open {
                let mut apply_ssh = false;
                let mut cancel_ssh = false;
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr(lang, TextKey::SystemSshRootLabel)).font(font_light(12.5)).color(t.sub));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.sys_ssh_pw)
                            .password(!self.sys_show_ssh_pw)
                            .hint_text(tr(lang, TextKey::SystemSshPwHint))
                            .desired_width(145.0)
                            .margin(egui::Margin::symmetric(8.0, 5.0)),
                    );
                    ui.label(RichText::new(tr(lang, TextKey::SystemSshConfirmLabel)).font(font_light(12.5)).color(t.sub));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.sys_ssh_pw_confirm)
                            .password(!self.sys_show_ssh_pw)
                            .hint_text(tr(lang, TextKey::SystemSshRepeatHint))
                            .desired_width(145.0)
                            .margin(egui::Margin::symmetric(8.0, 5.0)),
                    );
                    let (erec, eresp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                    if eresp.hovered() {
                        ui.painter().circle_filled(erec.center(), 14.0, t.pill_track);
                    }
                    icons::icon_eye(ui.painter(), erec.shrink(4.0), self.sys_show_ssh_pw, t.sub);
                    if eresp.clicked() {
                        self.sys_show_ssh_pw = !self.sys_show_ssh_pw;
                    }
                    if m3_button(ui, t, tr(lang, TextKey::SystemSshApplyBtn), BtnStyle::Filled).clicked() {
                        apply_ssh = true;
                    }
                    if m3_button(ui, t, tr(lang, TextKey::SystemSshCancelBtn), BtnStyle::Text).clicked() {
                        cancel_ssh = true;
                    }
                });
                if !self.sys_ssh_err.is_empty() {
                    ui.label(RichText::new(&self.sys_ssh_err).font(font_light(12.0)).color(t.warm));
                }
                thin_divider(ui, t);
                if cancel_ssh {
                    self.sys_ssh_editor_open = false;
                    self.sys_ssh_pw.clear();
                    self.sys_ssh_pw_confirm.clear();
                    self.sys_ssh_err.clear();
                } else if apply_ssh {
                    if self.sys_ssh_pw != self.sys_ssh_pw_confirm {
                        self.sys_ssh_err = tr(lang, TextKey::SystemSshPwMismatch).into();
                    } else if let Err(e) = validate_ssh_password_tr(lang, &self.sys_ssh_pw) {
                        self.sys_ssh_err = e.to_string();
                    } else {
                        let pw_send = self.sys_ssh_pw.clone();
                        self.sys_ssh_pw.clear();
                        self.sys_ssh_pw_confirm.clear();
                        self.sys_ssh_err.clear();
                        self.sys_ssh_editor_open = false;
                        if self.demo_mode {
                            self.snap.board_diag.ssh_enabled = true;
                        } else {
                            let _ = ipc_request(&json!({
                                "op": "set_ssh",
                                "enabled": true,
                                "password": pw_send,
                            }));
                            self.poll_daemon(false);
                        }
                        self.set_toast(tr(lang, TextKey::SystemSshReqSentToast));
                    }
                }
            }

            let mut open_wiz = false;
            group_row(
                ui,
                t,
                tr(lang, TextKey::SystemConfigureBoardTitle),
                tr(lang, TextKey::SystemConfigureBoardDesc),
                false,
                |ui| {
                    if m3_button(ui, t, tr(lang, TextKey::BoardConfigureBtn), BtnStyle::Tonal).clicked() {
                        open_wiz = true;
                    }
                },
            );
            if open_wiz {
                self.open_wizard_at_start();
            }
        });

        ui.add_space(14.0);

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, tr(lang, TextKey::SystemNotifyEyebrow));
            ui.add_space(12.0);

            group_row(
                ui,
                t,
                tr(lang, TextKey::SystemNotifyEnableTitle),
                tr(lang, TextKey::SystemNotifyEnableDesc),
                true,
                |ui| {
                    pc_changed |= m3_switch(ui, t, &mut self.edit_cfg.notify_enabled);
                },
            );

            group_row(
                ui,
                t,
                tr(lang, TextKey::SystemNotifyAppOnlyTitle),
                tr(lang, TextKey::SystemNotifyAppOnlyDesc),
                true,
                |ui| {
                    pc_changed |= m3_switch(ui, t, &mut self.edit_cfg.notify_app_only);
                },
            );

            group_row(
                ui,
                t,
                tr(lang, TextKey::SystemNotifyMuteNightTitle),
                tr(lang, TextKey::SystemNotifyMuteNightDesc),
                true,
                |ui| {
                    pc_changed |= m3_switch(ui, t, &mut self.edit_cfg.notify_mute_night);
                },
            );

            group_row(
                ui,
                t,
                tr(lang, TextKey::SystemNotifyMuteGamingTitle),
                tr(lang, TextKey::SystemNotifyMuteGamingDesc),
                true,
                |ui| {
                    pc_changed |= m3_switch(ui, t, &mut self.edit_cfg.notify_mute_gaming);
                },
            );

            ui.add_space(4.0);
            ui.label(RichText::new(tr(lang, TextKey::SystemNotifyAppsTitle)).font(font_light(14.0)).color(t.ink));
            ui.label(RichText::new(tr(lang, TextKey::SystemNotifyAppsDesc)).font(font_light(12.0)).color(t.sub));
            ui.add_space(8.0);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                for &preset in crate::notifications::NOTIFY_PRESET_APPS {
                    let active = self
                        .edit_cfg
                        .notify_allowed_apps
                        .iter()
                        .any(|a| a.eq_ignore_ascii_case(preset));
                    let style = if active { BtnStyle::Filled } else { BtnStyle::Tonal };
                    if m3_button(ui, t, preset, style).clicked() {
                        if active {
                            self.edit_cfg
                                .notify_allowed_apps
                                .retain(|a| !a.eq_ignore_ascii_case(preset));
                        } else {
                            self.edit_cfg.notify_allowed_apps.push(preset.to_string());
                        }
                        pc_changed = true;
                    }
                }
                let extras: Vec<String> = self
                    .edit_cfg
                    .notify_allowed_apps
                    .iter()
                    .filter(|a| {
                        !crate::notifications::NOTIFY_PRESET_APPS
                            .iter()
                            .any(|p| a.eq_ignore_ascii_case(p))
                    })
                    .cloned()
                    .collect();
                for ext in extras {
                    if m3_button(ui, t, &format!("{} ×", ext), BtnStyle::Filled).clicked() {
                        self.edit_cfg
                            .notify_allowed_apps
                            .retain(|a| !a.eq_ignore_ascii_case(&ext));
                        pc_changed = true;
                    }
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.notify_custom_app)
                        .hint_text(tr(lang, TextKey::SystemNotifyCustomHint))
                        .desired_width(190.0)
                        .margin(egui::Margin::symmetric(10.0, 6.0)),
                );
                let add_clicked =
                    m3_button(ui, t, tr(lang, TextKey::SystemNotifyAddBtn), BtnStyle::Tonal).clicked();
                let enter_pressed =
                    resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if add_clicked || enter_pressed {
                    let cand: String = self.notify_custom_app.trim().chars().take(32).collect();
                    if !cand.is_empty()
                        && !self
                            .edit_cfg
                            .notify_allowed_apps
                            .iter()
                            .any(|a| a.eq_ignore_ascii_case(&cand))
                    {
                        self.edit_cfg.notify_allowed_apps.push(cand);
                        pc_changed = true;
                    }
                    self.notify_custom_app.clear();
                }
            });
        });

        ui.add_space(14.0);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Desk Panel {}", env!("CARGO_PKG_VERSION")))
                    .font(font_light(12.5))
                    .color(t.muted),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if m3_button(ui, t, tr(lang, TextKey::SystemQuitBtn), BtnStyle::Text).clicked()
                    && !self.demo_mode
                {
                    let _ = ipc_request(&json!({"op": "quit"}));
                    std::process::exit(0);
                }
            });
        });

        if board_changed {
            self.sync_board();
        }
        if pc_changed {
            self.sync_pc();
        }
    }

    // ==================== PROCEDURA GUIDATA 5 PASSI (G4) ====================
    fn view_setup_wizard(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        let lang = self.lang();
        let mut req_close = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    RichText::new(tr(lang, TextKey::BoardConfigureBtn))
                        .font(font_xlight(26.0))
                        .color(t.ink),
                );
                ui.label(
                    RichText::new(tr(lang, TextKey::WizSubtitle))
                        .font(font_light(13.0))
                        .color(t.sub),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if m3_button(ui, t, tr(lang, TextKey::WizCloseBtn), BtnStyle::Text).clicked() {
                    req_close = true;
                }
                if let Some((ref msg, at)) = self.toast {
                    if at.elapsed() < Duration::from_secs(3) {
                        ui.add_space(8.0);
                        status_chip(ui, t, t.accent, msg);
                    }
                }
            });
        });
        if req_close {
            self.close_wizard();
            return;
        }

        ui.add_space(14.0);

        // Barra avanzamento 5 passi
        let step_titles = [
            tr(lang, TextKey::WizStep1Pill),
            tr(lang, TextKey::WizStep2Pill),
            tr(lang, TextKey::WizStep3Pill),
            tr(lang, TextKey::WizStep4Pill),
            tr(lang, TextKey::WizStep5Pill),
        ];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (idx, lbl) in step_titles.iter().enumerate() {
                let is_cur = idx == self.wizard_step;
                let is_done = idx < self.wizard_step;
                let fg = if is_cur {
                    t.ink
                } else if is_done {
                    t.ok
                } else {
                    t.muted
                };
                let galley = ui.painter().layout_no_wrap((*lbl).to_owned(), font_light(12.2), fg);
                let pill_w = galley.size().x + 26.0;
                let (prect, _) = ui.allocate_exact_size(Vec2::new(pill_w, 30.0), Sense::hover());
                let fill = if is_cur {
                    t.rail_active
                } else {
                    t.tile_fill
                };
                let stroke = if is_cur {
                    Stroke::new(1.3_f32, t.accent)
                } else {
                    t.pill_stroke()
                };
                ui.painter().rect(prect, Rounding::same(15.0), fill, stroke);
                ui.painter().galley(
                    Pos2::new(
                        prect.center().x - galley.size().x * 0.5,
                        prect.center().y - galley.size().y * 0.5,
                    ),
                    galley,
                    fg,
                );
            }
        });

        ui.add_space(16.0);

        match self.wizard_step {
            // -------------------- PASSO 1: COLLEGA IL CAVO --------------------
            0 => {
                let active_ip = self
                    .snap
                    .active_target
                    .split(':')
                    .next()
                    .unwrap_or("")
                    .to_string();
                let usb_disc_ip = self
                    .snap
                    .discovered
                    .iter()
                    .find(|b| b.link == "usb" || b.alt.iter().any(|a| a.starts_with("192.168.7.")))
                    .map(|b| b.ip.clone());
                let usb_connected = self.snap.connected
                    && (self.snap.board_diag.iface == "usb0" || link_kind(&active_ip) == "usb");
                let any_usb = usb_connected || usb_disc_ip.is_some();

                glass_card(ui, t, |ui| {
                    section_eyebrow(ui, t, tr(lang, TextKey::WizStep1Eyebrow));
                    ui.add_space(14.0);

                    ui.columns(2, |cols| {
                        let diag_w = (cols[0].available_width() - 6.0).max(220.0);
                        let (drect, _) =
                            cols[0].allocate_exact_size(Vec2::new(diag_w, 196.0), Sense::hover());
                        icons::draw_cn7_board_diagram(
                            cols[0].painter(),
                            drect,
                            t.dark,
                            t.accent,
                            t.ok,
                            t.ink,
                            t.sub,
                            any_usb,
                        );

                        cols[1].vertical(|ui| {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(tr(lang, TextKey::WizStep1Heading))
                                    .font(font_light(18.0))
                                    .color(t.ink),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(tr(lang, TextKey::WizStep1Body))
                                    .font(font_light(13.0))
                                    .color(t.sub),
                            );
                            ui.add_space(16.0);

                            if usb_connected {
                                let ip_lbl = if !active_ip.is_empty() {
                                    active_ip.as_str()
                                } else {
                                    "192.168.7.1"
                                };
                                status_chip(
                                    ui,
                                    t,
                                    t.ok,
                                    &format!("{} ({})", tr(lang, TextKey::WizStep1FoundUsbPrefix), ip_lbl),
                                );
                            } else if let Some(ref bip) = usb_disc_ip {
                                status_chip(
                                    ui,
                                    t,
                                    t.ok,
                                    &format!("{} ({})", tr(lang, TextKey::WizStep1FoundUsbPrefix), bip),
                                );
                            } else if self.snap.connected {
                                status_chip(
                                    ui,
                                    t,
                                    t.ok,
                                    &format!("{} ({})", tr(lang, TextKey::WizStep1FoundLanPrefix), active_ip),
                                );
                            } else {
                                ui.horizontal(|ui| {
                                    status_chip(ui, t, t.warm, tr(lang, TextKey::WizStep1Waiting));
                                    ui.add_space(6.0);
                                    if m3_button(ui, t, tr(lang, TextKey::WizStep1SearchNow), BtnStyle::Tonal).clicked()
                                        && !self.demo_mode
                                    {
                                        let _ = ipc_request(&json!({"op": "discover_now"}));
                                        self.poll_daemon(false);
                                    }
                                });
                            }
                        });
                    });

                    ui.add_space(18.0);
                    thin_divider(ui, t);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let can_next = self.snap.connected || any_usb || self.demo_mode;
                            if can_next {
                                if m3_button(ui, t, tr(lang, TextKey::WizStep1Continue), BtnStyle::Filled).clicked() {
                                    self.wiz_local_err.clear();
                                    self.wizard_step = 1;
                                    if !self.demo_mode {
                                        let _ = ipc_request(&json!({"op": "wifi_scan"}));
                                        self.poll_daemon(false);
                                    }
                                }
                            } else {
                                status_chip(ui, t, t.muted, tr(lang, TextKey::WizStep1NeedUsb));
                            }
                        });
                    });
                });
            }

            // -------------------- PASSO 2: RETE WI-FI --------------------
            1 => {
                let scan = self.snap.wifi_scan.clone();
                let ws = self.snap.wifi_setup.clone();
                let mut do_rescan = false;
                let mut do_connect = false;
                let mut go_next = false;
                let mut go_prev = false;

                glass_card(ui, t, |ui| {
                    ui.horizontal(|ui| {
                        section_eyebrow(ui, t, tr(lang, TextKey::WizStep2Eyebrow));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if scan.scanning {
                                status_chip(ui, t, t.accent, tr(lang, TextKey::WizStep2Scanning));
                            } else if m3_button(ui, t, tr(lang, TextKey::WizStep2Refresh), BtnStyle::Tonal).clicked() {
                                do_rescan = true;
                            }
                        });
                    });
                    ui.add_space(10.0);

                    if scan.state == "error" || scan.state == "unsupported" {
                        ui.label(
                            RichText::new(&scan.message)
                                .font(font_light(12.5))
                                .color(t.warm),
                        );
                        ui.add_space(6.0);
                    }

                    // Elenco reti rilevate
                    egui::ScrollArea::vertical()
                        .id_salt("wiz_wifi_nets_scroll")
                        .max_height(195.0)
                        .show(ui, |ui| {
                            if scan.nets.is_empty() && !scan.scanning {
                                ui.label(
                                    RichText::new(tr(lang, TextKey::WizStep2NoNets))
                                        .font(font_light(12.5))
                                        .color(t.sub),
                                );
                            }
                            for net in &scan.nets {
                                let selected = !self.wiz_hidden_ssid_mode
                                    && self.wiz_selected_ssid == net.ssid;
                                let row_w = ui.available_width();
                                let (rrect, resp) =
                                    ui.allocate_exact_size(Vec2::new(row_w, 38.0), Sense::click());
                                if resp.clicked() {
                                    self.wiz_hidden_ssid_mode = false;
                                    self.wiz_selected_ssid = net.ssid.clone();
                                    self.wiz_selected_secure = net.secure;
                                    self.wiz_local_err.clear();
                                }
                                let bg = if selected {
                                    t.rail_active
                                } else if resp.hovered() {
                                    t.pill_track
                                } else {
                                    Color32::TRANSPARENT
                                };
                                if bg != Color32::TRANSPARENT {
                                    ui.painter().rect_filled(rrect, Rounding::same(12.0), bg);
                                }
                                let bar_r = Rect::from_center_size(
                                    Pos2::new(rrect.left() + 18.0, rrect.center().y),
                                    Vec2::splat(16.0),
                                );
                                icons::icon_wifi_bars(
                                    ui.painter(),
                                    bar_r,
                                    net.signal_bars(),
                                    if selected { t.accent } else { t.ink },
                                    t.divider,
                                );
                                let ng = ui.painter().layout_no_wrap(
                                    net.ssid.clone(),
                                    font_light(13.8),
                                    t.ink,
                                );
                                ui.painter().galley(
                                    Pos2::new(rrect.left() + 36.0, rrect.center().y - ng.size().y * 0.5),
                                    ng,
                                    t.ink,
                                );
                                let meta = format!(
                                    "{} · {} dBm",
                                    if net.secure {
                                        tr(lang, TextKey::WizStep2Secure)
                                    } else {
                                        tr(lang, TextKey::WizStep2Open)
                                    },
                                    net.dbm
                                );
                                let mg = ui.painter().layout_no_wrap(meta, font_light(11.8), t.sub);
                                ui.painter().galley(
                                    Pos2::new(
                                        rrect.right() - mg.size().x - 14.0,
                                        rrect.center().y - mg.size().y * 0.5,
                                    ),
                                    mg,
                                    t.sub,
                                );
                            }

                            // Voce "Rete nascosta..."
                            let row_w = ui.available_width();
                            let (hrect, hresp) =
                                ui.allocate_exact_size(Vec2::new(row_w, 36.0), Sense::click());
                            if hresp.clicked() {
                                self.wiz_hidden_ssid_mode = true;
                                self.wiz_selected_secure = true;
                                self.wiz_local_err.clear();
                            }
                            if self.wiz_hidden_ssid_mode {
                                ui.painter().rect_filled(hrect, Rounding::same(12.0), t.rail_active);
                            } else if hresp.hovered() {
                                ui.painter().rect_filled(hrect, Rounding::same(12.0), t.pill_track);
                            }
                            let hg = ui.painter().layout_no_wrap(
                                tr(lang, TextKey::WizStep2HiddenItem).to_owned(),
                                font_light(13.5),
                                t.accent,
                            );
                            ui.painter().galley(
                                Pos2::new(hrect.left() + 36.0, hrect.center().y - hg.size().y * 0.5),
                                hg,
                                t.accent,
                            );
                        });

                    thin_divider(ui, t);

                    if self.wiz_hidden_ssid_mode {
                        group_row(
                            ui,
                            t,
                            tr(lang, TextKey::WizStep2SsidLabel),
                            tr(lang, TextKey::WizStep2SsidDesc),
                            true,
                            |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.wiz_hidden_ssid)
                                        .hint_text(tr(lang, TextKey::WizStep2SsidHint))
                                        .desired_width(220.0)
                                        .margin(egui::Margin::symmetric(10.0, 6.0)),
                                );
                            },
                        );
                    }

                    let chosen_ssid = if self.wiz_hidden_ssid_mode {
                        self.wiz_hidden_ssid.trim().to_string()
                    } else {
                        self.wiz_selected_ssid.clone()
                    };

                    if !chosen_ssid.is_empty() || self.wiz_hidden_ssid_mode {
                        group_row(
                            ui,
                            t,
                            tr(lang, TextKey::WizStep2PskLabel),
                            tr(lang, TextKey::WizStep2PskDesc),
                            false,
                            |ui| {
                                let (erec, eresp) =
                                    ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                                if eresp.hovered() {
                                    ui.painter().circle_filled(erec.center(), 15.0, t.pill_track);
                                }
                                icons::icon_eye(
                                    ui.painter(),
                                    erec.shrink(4.0),
                                    self.wiz_show_wifi_psk,
                                    t.sub,
                                );
                                if eresp.clicked() {
                                    self.wiz_show_wifi_psk = !self.wiz_show_wifi_psk;
                                }
                                ui.add_space(4.0);
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.wiz_wifi_psk)
                                        .password(!self.wiz_show_wifi_psk)
                                        .hint_text(tr(lang, TextKey::WizStep2PskHint))
                                        .desired_width(210.0)
                                        .margin(egui::Margin::symmetric(10.0, 6.0)),
                                );
                            },
                        );
                    }

                    // Avanzamento ed esito di wifi_status
                    ui.add_space(8.0);
                    if !self.wiz_local_err.is_empty() {
                        ui.label(
                            RichText::new(&self.wiz_local_err)
                                .font(font_light(12.5))
                                .color(t.warm),
                        );
                    } else if ws.state == "connecting" {
                        status_chip(
                            ui,
                            t,
                            t.accent,
                            tr(lang, TextKey::WizStep2Connecting),
                        );
                    } else if ws.state == "connected" {
                        status_chip(
                            ui,
                            t,
                            t.ok,
                            &format!("{} {} · IP {}", tr(lang, TextKey::WizStep2ConnectedFmt), ws.ssid, ws.ip),
                        );
                    } else if ws.state == "failed" || ws.state == "error" || ws.state == "unsupported" {
                        ui.horizontal(|ui| {
                            let reason_txt = if !ws.message.is_empty() {
                                ws.message.as_str()
                            } else {
                                tr(lang, TextKey::WizStep2FailedDefault)
                            };
                            ui.label(
                                RichText::new(reason_txt)
                                    .font(font_light(12.5))
                                    .color(t.warm),
                            );
                            ui.add_space(8.0);
                            if m3_button(ui, t, tr(lang, TextKey::WizStep2RetryBtn), BtnStyle::Tonal).clicked() {
                                do_connect = true;
                            }
                        });
                    }

                    ui.add_space(12.0);
                    thin_divider(ui, t);
                    ui.horizontal(|ui| {
                        if m3_button(ui, t, tr(lang, TextKey::WizStep2BackBtn), BtnStyle::Text).clicked() {
                            go_prev = true;
                        }
                        if m3_button(ui, t, tr(lang, TextKey::WizStep2SkipBtn), BtnStyle::Text).clicked() {
                            go_next = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ws.state == "connected" {
                                if m3_button(ui, t, tr(lang, TextKey::WizStep1Continue), BtnStyle::Filled).clicked() {
                                    go_next = true;
                                }
                            } else {
                                let busy = ws.state == "connecting";
                                if !busy && m3_button(ui, t, tr(lang, TextKey::WizStep2ConnectBtn), BtnStyle::Filled).clicked() {
                                    do_connect = true;
                                }
                            }
                        });
                    });
                });

                if do_rescan && !self.demo_mode {
                    let _ = ipc_request(&json!({"op": "wifi_scan"}));
                    self.poll_daemon(false);
                }
                if do_connect {
                    let ssid = if self.wiz_hidden_ssid_mode {
                        self.wiz_hidden_ssid.trim().to_string()
                    } else {
                        self.wiz_selected_ssid.clone()
                    };
                    if let Err(e) = validate_wifi_ssid_tr(lang, &ssid) {
                        self.wiz_local_err = e.to_string();
                    } else if let Err(e) = validate_wifi_psk_tr(lang, &self.wiz_wifi_psk) {
                        self.wiz_local_err = e.to_string();
                    } else {
                        self.wiz_local_err.clear();
                        let psk_send = self.wiz_wifi_psk.clone();
                        self.wiz_wifi_psk.clear();
                        if self.demo_mode {
                            self.snap.wifi_setup = WifiSetupStatus {
                                state: "connected".into(),
                                ssid: ssid.clone(),
                                ip: "192.168.1.135".into(),
                                reason: String::new(),
                                message: tr(lang, TextKey::WizStep2ConnectedFmt).into(),
                            };
                            self.snap.board_diag.wifi_ip = "192.168.1.135".into();
                        } else {
                            let _ = ipc_request(&json!({
                                "op": "set_wifi",
                                "ssid": ssid,
                                "psk": psk_send,
                            }));
                            self.poll_daemon(false);
                        }
                    }
                }
                if go_prev {
                    self.wiz_local_err.clear();
                    self.wizard_step = 0;
                } else if go_next {
                    self.wiz_local_err.clear();
                    self.wiz_wifi_psk.clear();
                    if self.wiz_token.trim().is_empty() {
                        self.wiz_token = if self.demo_mode {
                            "DP-Demo7K9mX4pQ2w".into()
                        } else {
                            generate_secure_token()
                        };
                    }
                    self.wizard_step = 2;
                }
            }

            // -------------------- PASSO 3: CODICE DI SICUREZZA --------------------
            2 => {
                let mut regen = false;
                let mut copy = false;
                let mut go_prev = false;
                let mut save_and_next = false;

                glass_card(ui, t, |ui| {
                    section_eyebrow(ui, t, tr(lang, TextKey::WizStep3Eyebrow));
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(tr(lang, TextKey::WizStep3Heading))
                            .font(font_light(18.0))
                            .color(t.ink),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(tr(lang, TextKey::WizStep3Body))
                            .font(font_light(13.0))
                            .color(t.sub),
                    );
                    ui.add_space(16.0);

                    group_row(
                        ui,
                        t,
                        tr(lang, TextKey::WizStep3CodeLabel),
                        tr(lang, TextKey::WizStep3CodeDesc),
                        false,
                        |ui| {
                            if m3_button(ui, t, tr(lang, TextKey::WizStep3RegenBtn), BtnStyle::Tonal).clicked() {
                                regen = true;
                            }
                            if m3_button(ui, t, tr(lang, TextKey::SystemCopyBtn), BtnStyle::Tonal).clicked() {
                                copy = true;
                            }
                            ui.add_space(4.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.wiz_token)
                                    .desired_width(190.0)
                                    .margin(egui::Margin::symmetric(10.0, 6.0)),
                            );
                        },
                    );

                    if !self.wiz_local_err.is_empty() {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(&self.wiz_local_err)
                                .font(font_light(12.5))
                                .color(t.warm),
                        );
                    }

                    ui.add_space(18.0);
                    thin_divider(ui, t);
                    ui.horizontal(|ui| {
                        if m3_button(ui, t, tr(lang, TextKey::WizStep2BackBtn), BtnStyle::Text).clicked() {
                            go_prev = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if m3_button(ui, t, tr(lang, TextKey::WizStep3SaveNextBtn), BtnStyle::Filled).clicked() {
                                save_and_next = true;
                            }
                        });
                    });
                });

                if regen {
                    self.wiz_token = generate_secure_token();
                    self.wiz_local_err.clear();
                }
                if copy {
                    ui.ctx().copy_text(self.wiz_token.clone());
                    self.set_toast(tr(lang, TextKey::WizStep3CopiedToast));
                }
                if go_prev {
                    self.wiz_local_err.clear();
                    self.wizard_step = 1;
                } else if save_and_next {
                    let clean: String = self
                        .wiz_token
                        .trim()
                        .chars()
                        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                        .take(22)
                        .collect();
                    if clean.len() < 8 {
                        self.wiz_local_err = tr(lang, TextKey::WizStep3MinLenErr).into();
                    } else {
                        self.wiz_local_err.clear();
                        self.wiz_token = clean.clone();
                        self.edit_cfg.lan_token = clean;
                        self.sync_pc();
                        self.wizard_step = 3;
                    }
                }
            }

            // -------------------- PASSO 4: ACCESSO SSH --------------------
            3 => {
                let mut go_prev = false;
                let mut apply_step = false;

                glass_card(ui, t, |ui| {
                    section_eyebrow(ui, t, tr(lang, TextKey::WizStep4Eyebrow));
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(tr(lang, TextKey::WizStep4Heading))
                            .font(font_light(18.0))
                            .color(t.ink),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(tr(lang, TextKey::WizStep4Body))
                            .font(font_light(13.0))
                            .color(t.sub),
                    );
                    ui.add_space(16.0);

                    group_row(
                        ui,
                        t,
                        tr(lang, TextKey::WizStep4EnableTitle),
                        tr(lang, TextKey::WizStep4EnableDesc),
                        self.wiz_ssh_enabled,
                        |ui| {
                            if m3_switch(ui, t, &mut self.wiz_ssh_enabled) {
                                self.wiz_local_err.clear();
                            }
                        },
                    );

                    if self.wiz_ssh_enabled {
                        group_row(
                            ui,
                            t,
                            tr(lang, TextKey::WizStep4PwTitle),
                            tr(lang, TextKey::WizStep4PwDesc),
                            true,
                            |ui| {
                                let (erec, eresp) =
                                    ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                                if eresp.hovered() {
                                    ui.painter().circle_filled(erec.center(), 15.0, t.pill_track);
                                }
                                icons::icon_eye(
                                    ui.painter(),
                                    erec.shrink(4.0),
                                    self.wiz_show_ssh_pw,
                                    t.sub,
                                );
                                if eresp.clicked() {
                                    self.wiz_show_ssh_pw = !self.wiz_show_ssh_pw;
                                }
                                ui.add_space(4.0);
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.wiz_ssh_pw)
                                        .password(!self.wiz_show_ssh_pw)
                                        .hint_text(tr(lang, TextKey::WizStep4PwHint))
                                        .desired_width(200.0)
                                        .margin(egui::Margin::symmetric(10.0, 6.0)),
                                );
                            },
                        );

                        group_row(
                            ui,
                            t,
                            tr(lang, TextKey::WizStep4ConfirmTitle),
                            tr(lang, TextKey::WizStep4ConfirmDesc),
                            false,
                            |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.wiz_ssh_pw_confirm)
                                        .password(!self.wiz_show_ssh_pw)
                                        .hint_text(tr(lang, TextKey::WizStep4ConfirmHint))
                                        .desired_width(200.0)
                                        .margin(egui::Margin::symmetric(10.0, 6.0)),
                                );
                            },
                        );
                    }

                    if !self.wiz_local_err.is_empty() {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(&self.wiz_local_err)
                                .font(font_light(12.5))
                                .color(t.warm),
                        );
                    } else if self.wiz_waiting_ssh {
                        ui.add_space(8.0);
                        status_chip(ui, t, t.accent, tr(lang, TextKey::WizStep4Configuring));
                    }

                    ui.add_space(18.0);
                    thin_divider(ui, t);
                    ui.horizontal(|ui| {
                        if m3_button(ui, t, tr(lang, TextKey::WizStep2BackBtn), BtnStyle::Text).clicked() {
                            go_prev = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if !self.wiz_waiting_ssh
                                && m3_button(ui, t, tr(lang, TextKey::WizStep1Continue), BtnStyle::Filled).clicked()
                            {
                                apply_step = true;
                            }
                        });
                    });
                });

                if go_prev {
                    self.wiz_local_err.clear();
                    self.wiz_waiting_ssh = false;
                    self.wizard_step = 2;
                } else if apply_step {
                    if self.wiz_ssh_enabled {
                        if self.wiz_ssh_pw != self.wiz_ssh_pw_confirm {
                            self.wiz_local_err = tr(lang, TextKey::WizStep4PwMismatch).into();
                        } else if let Err(e) = validate_ssh_password_tr(lang, &self.wiz_ssh_pw) {
                            self.wiz_local_err = e.to_string();
                        } else {
                            self.wiz_local_err.clear();
                            let pw_send = self.wiz_ssh_pw.clone();
                            if self.demo_mode {
                                self.wiz_ssh_pw.clear();
                                self.wiz_ssh_pw_confirm.clear();
                                self.snap.board_diag.ssh_enabled = true;
                                self.wizard_step = 4;
                            } else {
                                self.wiz_waiting_ssh = true;
                                let _ = ipc_request(&json!({
                                    "op": "set_ssh",
                                    "enabled": true,
                                    "password": pw_send,
                                }));
                                self.poll_daemon(false);
                            }
                        }
                    } else {
                        self.wiz_local_err.clear();
                        self.wiz_ssh_pw.clear();
                        self.wiz_ssh_pw_confirm.clear();
                        if self.demo_mode {
                            self.snap.board_diag.ssh_enabled = false;
                            self.wizard_step = 4;
                        } else {
                            let _ = ipc_request(&json!({
                                "op": "set_ssh",
                                "enabled": false,
                            }));
                            self.poll_daemon(false);
                            self.wizard_step = 4;
                        }
                    }
                }
            }

            // -------------------- PASSO 5: FATTO --------------------
            _ => {
                let mut go_prev = false;
                let mut finish = false;

                let wifi_ssid = if !self.snap.wifi_setup.ssid.is_empty() {
                    self.snap.wifi_setup.ssid.clone()
                } else if !self.wiz_selected_ssid.is_empty() {
                    self.wiz_selected_ssid.clone()
                } else {
                    tr(lang, TextKey::WizStep5Unchanged).into()
                };
                let (wifi_ip, wifi_ip_ok) = if !self.snap.wifi_setup.ip.is_empty() {
                    (self.snap.wifi_setup.ip.clone(), true)
                } else if !self.snap.board_diag.wifi_ip.is_empty() {
                    (self.snap.board_diag.wifi_ip.clone(), true)
                } else {
                    (tr(lang, TextKey::WizStep5NotConnected).into(), false)
                };
                let ssh_on = self.wiz_ssh_enabled || self.snap.board_diag.ssh_enabled;
                let ssh_state = if ssh_on {
                    tr(lang, TextKey::SystemSshActiveChip)
                } else {
                    tr(lang, TextKey::SystemSshOffChip)
                };

                glass_card(ui, t, |ui| {
                    section_eyebrow(ui, t, tr(lang, TextKey::WizStep5Eyebrow));
                    ui.add_space(14.0);

                    ui.horizontal(|ui| {
                        let (crec, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                        icons::icon_check_circle(ui.painter(), crec, t.ok);
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(tr(lang, TextKey::WizStep5ReadyTitle))
                                    .font(font_light(19.0))
                                    .color(t.ink),
                            );
                            ui.label(
                                RichText::new(tr(lang, TextKey::WizStep5ReadySub))
                                    .font(font_light(13.0))
                                    .color(t.sub),
                            );
                        });
                    });

                    ui.add_space(16.0);
                    thin_divider(ui, t);

                    group_row(ui, t, tr(lang, TextKey::WizStep5WifiNetLabel), "", true, |ui| {
                        ui.label(RichText::new(&wifi_ssid).font(font_light(13.5)).color(t.ink));
                    });
                    group_row(ui, t, tr(lang, TextKey::WizStep5WifiIpLabel), "", true, |ui| {
                        status_chip(
                            ui,
                            t,
                            if wifi_ip_ok { t.ok } else { t.muted },
                            &wifi_ip,
                        );
                    });
                    group_row(ui, t, tr(lang, TextKey::WizStep5TokenLabel), "", true, |ui| {
                        let has_tok = !self.edit_cfg.lan_token.trim().is_empty();
                        status_chip(
                            ui,
                            t,
                            if has_tok { t.ok } else { t.warm },
                            if has_tok {
                                tr(lang, TextKey::SystemSshActiveChip)
                            } else {
                                tr(lang, TextKey::WizStep5NotSet)
                            },
                        );
                    });
                    group_row(ui, t, tr(lang, TextKey::WizStep5SshLabel), "", false, |ui| {
                        status_chip(
                            ui,
                            t,
                            if ssh_on { t.ok } else { t.muted },
                            ssh_state,
                        );
                    });

                    ui.add_space(18.0);
                    thin_divider(ui, t);
                    ui.horizontal(|ui| {
                        if m3_button(ui, t, tr(lang, TextKey::WizStep2BackBtn), BtnStyle::Text).clicked() {
                            go_prev = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if m3_button(ui, t, tr(lang, TextKey::WizStep5FinishBtn), BtnStyle::Filled).clicked() {
                                finish = true;
                            }
                        });
                    });
                });

                if go_prev {
                    self.wizard_step = 3;
                } else if finish {
                    if !self.demo_mode {
                        self.edit_cfg.auto_discover = true;
                        if wifi_ip_ok {
                            self.edit_cfg.board_target = format!("{}:7777", wifi_ip);
                        }
                        self.sync_pc();
                        let _ = ipc_request(&json!({"op": "discover_now"}));
                    }
                    self.close_wizard();
                }
            }
        }
    }
}

impl eframe::App for DesktopPanelApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.demo_mode && self.last_poll.elapsed() >= Duration::from_millis(850) {
            self.last_poll = Instant::now();
            self.poll_daemon(false);
        }
        if !self.demo_mode {
            ctx.request_repaint_after(Duration::from_millis(850));
        }

        let theme = GlassTheme::for_accent(self.dark_ui, self.edit_cfg.board.accent);
        apply_base_visuals(ctx, &theme);
        paint_liquid_backdrop(ctx, &theme);

        self.render_sidebar(ctx, &theme);

        egui::CentralPanel::default()
            .frame(egui::Frame::none().inner_margin(egui::Margin {
                left: 10.0,
                right: 26.0,
                top: 22.0,
                bottom: 20.0,
            }))
            .show(ctx, |ui| {
                let content_w = ui.available_width();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(content_w);
                        ui.set_max_width(content_w);
                        if self.wizard_open {
                            self.view_setup_wizard(ui, &theme);
                        } else {
                            match self.section {
                                NavSection::Overview => self.view_overview(ui, &theme),
                                NavSection::Board => self.view_board(ui, &theme),
                                NavSection::Appearance => self.view_appearance(ui, &theme),
                                NavSection::Display => self.view_display(ui, &theme),
                                NavSection::Weather => self.view_weather(ui, &theme),
                                NavSection::Actions => self.view_actions(ui, &theme),
                                NavSection::Gaming => self.view_gaming(ui, &theme),
                                NavSection::System => self.view_system(ui, &theme),
                            }
                        }
                    });
            });

        // Esportazione screenshot (--dump-ui <percorso.png> [--dark] [--page N] [--wizard-step S] [--demo])
        if let Some(ref out_path) = self.dump_path.clone() {
            ctx.request_repaint();
            self.dump_frames += 1;
            if self.dump_frames == 6 && !self.dump_requested {
                self.dump_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
            let shots: Vec<_> = ctx.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| {
                        if let egui::Event::Screenshot { image, .. } = e {
                            Some(std::sync::Arc::clone(image))
                        } else {
                            None
                        }
                    })
                    .collect()
            });
            if let Some(img) = shots.first() {
                let w = img.width() as u32;
                let h = img.height() as u32;
                let mut rgba = Vec::with_capacity((w * h * 4) as usize);
                for px in &img.pixels {
                    rgba.extend_from_slice(&px.to_array());
                }
                if let Some(buf) = image::RgbaImage::from_raw(w, h, rgba) {
                    let _ = buf.save(out_path);
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

pub fn run_settings_window(
    dump_path: Option<PathBuf>,
    force_dark: bool,
    start_page: Option<usize>,
    start_wizard_step: Option<usize>,
    demo_mode: bool,
    lang_override: Option<AppLang>,
) {
    let start_dark = if dump_path.is_some() {
        force_dark
    } else {
        force_dark || detect_windows_dark_theme()
    };
    let init_lang = if let Some(l) = lang_override {
        l
    } else if demo_mode {
        crate::i18n::detect_windows_ui_lang()
    } else {
        resolve_app_lang(crate::config::load_config().app_lang)
    };
    let title = tr(init_lang, TextKey::WindowTitle);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([1120.0, 720.0])
            .with_min_inner_size([960.0, 640.0]),
        ..Default::default()
    };

    let _ = eframe::run_native(
        title,
        options,
        Box::new(move |cc| {
            install_app_fonts(&cc.egui_ctx);
            Ok(Box::new(DesktopPanelApp::new(
                dump_path,
                start_dark,
                start_page,
                start_wizard_step,
                demo_mode,
                lang_override,
            )))
        }),
    );
}
