pub mod icons;
pub mod theme;

use crate::config::{AgentConfig, DaemonSnapshot, DiscoveredBoard};
use crate::daemon::ipc_request;
use crate::discovery_logic::{active_link_label, link_kind, link_label};
use crate::gaming::GamingMetrics;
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
    GlassTheme, ACCENT_DARK_RGB, ACCENT_LIGHT_RGB, ACCENT_NAMES,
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

    const ALL: [(Self, &'static str); 8] = [
        (Self::Overview, "Panoramica"),
        (Self::Board, "Board"),
        (Self::Appearance, "Aspetto"),
        (Self::Display, "Schermo"),
        (Self::Weather, "Meteo"),
        (Self::Actions, "Azioni"),
        (Self::Gaming, "Gaming"),
        (Self::System, "Sistema"),
    ];
}

const SYS_ACTIONS: [(&str, &str); 7] = [
    ("mute_master", "Muto / Attivo Audio Master"),
    ("mic_mute", "Muto / Attivo Microfono"),
    ("play_pause", "Play / Pausa Multimedia"),
    ("next_track", "Traccia Successiva"),
    ("screenclip", "Cattura Schermo (Win+Shift+S)"),
    ("lock_pc", "Blocca Sessione Windows"),
    ("taskmgr", "Gestione attività"),
];

fn fmt_comma(v: f32, decimals: usize) -> String {
    format!("{:.*}", decimals, v).replace('.', ",")
}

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

fn format_uptime_it(secs: u64) -> String {
    let m = secs / 60;
    let h = m / 60;
    if h > 0 {
        format!("Online da {} h {} min", h, m % 60)
    } else {
        format!("Online da {} min", m.max(1))
    }
}

fn format_kbps_it(kbps: f32) -> String {
    let mb_s = kbps / 8000.0;
    if mb_s >= 0.95 {
        format!("{} MB/s", fmt_comma(mb_s, 1))
    } else {
        let kb_s = kbps / 8.0;
        format!("{:.0} KB/s", kb_s.max(0.0))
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

fn make_demo_snapshot() -> DaemonSnapshot {
    let mut cfg = AgentConfig::default();
    cfg.city = "Acireale".into();
    cfg.city_admin1 = "Sicilia".into();
    cfg.city_country = "Italia".into();
    cfg.city_lat = Some(37.6122);
    cfg.city_lon = Some(15.1660);
    cfg.board_target = "192.168.1.135:7777".into();
    cfg.board.night_enabled = true;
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
            weather_summary: "Acireale · 11,0°C".into(),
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
            os: "OpenSTLinux 6.18".into(),
            cpu_pct: 9,
            soc_temp: 41.0,
            ram_used_mb: 155,
            ram_total_mb: 385,
            uptime_s: 8040,
            ip: "192.168.1.135".into(),
            iface: "wlan0".into(),
            wifi_dbm: -49,
        },
        bundled_fw_available: true,
        bundled_fw_version: env!("CARGO_PKG_VERSION").into(),
        fw_ota: crate::config::FwOtaStatus {
            state: "idle".into(),
            pct: 0,
            message: String::new(),
        },
    }
}

pub struct DesktopPanelApp {
    section: NavSection,
    dark_ui: bool,
    demo_mode: bool,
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
}

impl DesktopPanelApp {
    pub fn new(
        dump_path: Option<PathBuf>,
        start_dark: bool,
        start_page: Option<usize>,
        demo_mode: bool,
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

        let mut app = Self {
            section: start_page.map(NavSection::from_index).unwrap_or(NavSection::Overview),
            dark_ui: start_dark,
            demo_mode,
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
        };
        if demo_mode {
            let demo = make_demo_snapshot();
            app.edit_cfg = demo.cfg.clone();
            app.edit_autostart = demo.autostart;
            app.night_start_text = format_mins_hhmm(demo.cfg.board.night_start_min);
            app.night_end_text = format_mins_hhmm(demo.cfg.board.night_end_min);
            app.snap = demo;
            app.city_results = vec![
                CitySearchResult {
                    name: "Acireale".into(),
                    admin1: "Sicilia".into(),
                    country: "Italia".into(),
                    latitude: 37.6122,
                    longitude: 15.1660,
                },
                CitySearchResult {
                    name: "Catania".into(),
                    admin1: "Sicilia".into(),
                    country: "Italia".into(),
                    latitude: 37.5079,
                    longitude: 15.0830,
                },
                CitySearchResult {
                    name: "Milano".into(),
                    admin1: "Lombardia".into(),
                    country: "Italia".into(),
                    latitude: 45.4643,
                    longitude: 9.1895,
                },
            ];
        } else {
            app.poll_daemon(true);
        }
        app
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
                    self.snap = snap;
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
            "cpu_temp": self.edit_cfg.cpu_temp,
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
                            for (sec, label) in NavSection::ALL {
                                let active = self.section == sec;
                                let row_w = ui.available_width();
                                let (rect, r) = ui.allocate_exact_size(Vec2::new(row_w, 38.0), Sense::click());
                                if r.clicked() {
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
                                    "Board connessa"
                                } else {
                                    "In attesa"
                                };
                                let sg = ui.painter().layout_no_wrap(st_txt.to_owned(), font_light(12.0), t.ink);
                                ui.painter().galley(Pos2::new(frect.left() + 24.0, frect.top() + 10.0), sg, t.ink);

                                let sub_str = if self.snap.connected {
                                    let ip_clean = self.snap.active_target.split(':').next().unwrap_or("192.168.1.135");
                                    let kind_lbl = active_link_label(&self.snap.board_diag.iface, ip_clean);
                                    format!("{} · {}", kind_lbl, ip_clean)
                                } else {
                                    "Ricerca :7777".to_string()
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
        let conn_chip = if self.snap.connected {
            let target_ip = self.snap.active_target.split(':').next().unwrap_or("");
            let link = active_link_label(&self.snap.board_diag.iface, target_ip);
            Some((t.ok, format!("Connessa · {}", link)))
        } else {
            Some((t.warm, "Board non trovata".into()))
        };
        self.page_header(ui, t, "Panoramica", "Il PC e la board in tempo reale", conn_chip);

        let pv = &self.snap.preview;
        ui.columns(4, |cols| {
            // Card 1: Processore
            glass_card_pad(&mut cols[0], t, egui::Margin::same(16.0), 22.0, |ui| {
                section_eyebrow(ui, t, "Processore");
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("{:.0} %", pv.cpu_load))
                        .font(font_xlight(28.0))
                        .color(t.ink),
                );
                let sub = match pv.cpu_temp {
                    Some(ct) => format!("{:.0} °C · Attivo", ct),
                    None => "Temp. non attiva".into(),
                };
                ui.label(RichText::new(sub).font(font_light(12.0)).color(t.sub));
                ui.add_space(8.0);
                let (sr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::hover());
                let vals: Vec<f32> = self.cpu_hist.iter().copied().collect();
                icons::draw_sparkline(ui.painter(), sr, &vals, t.accent);
            });

            // Card 2: Scheda video
            glass_card_pad(&mut cols[1], t, egui::Margin::same(16.0), 22.0, |ui| {
                section_eyebrow(ui, t, "Scheda video");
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
                    "Nessuna GPU NVML".into()
                };
                ui.label(RichText::new(gsub).font(font_light(11.5)).color(t.sub));
                ui.add_space(8.0);
                let (sr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::hover());
                let vals: Vec<f32> = self.gpu_hist.iter().copied().collect();
                icons::draw_sparkline(ui.painter(), sr, &vals, t.ok);
            });

            // Card 3: Memoria
            glass_card_pad(&mut cols[2], t, egui::Margin::same(16.0), 22.0, |ui| {
                section_eyebrow(ui, t, "Memoria");
                ui.add_space(6.0);
                let tot = pv.ram_total_gb.max(1.0);
                ui.label(
                    RichText::new(format!("{} / {:.0} GB", fmt_comma(pv.ram_used_gb, 1), tot))
                        .font(font_xlight(26.0))
                        .color(t.ink),
                );
                let vsub = match (pv.vram_used_gb, pv.vram_total_gb) {
                    (Some(vu), Some(vt)) => format!("VRAM {} / {:.0} GB", fmt_comma(vu, 1), vt),
                    _ => "RAM di sistema".into(),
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
                section_eyebrow(ui, t, "Rete");
                ui.add_space(6.0);
                let ptxt = pv.ping_ms.map(|p| format!("{} ms", p)).unwrap_or_else(|| "—".into());
                ui.label(RichText::new(ptxt).font(font_xlight(28.0)).color(t.ink));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (drec, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                    icons::icon_arrow_up_down(ui.painter(), drec, false, t.accent);
                    ui.label(RichText::new(format_kbps_it(pv.net_down_kbps)).font(font_light(11.8)).color(t.sub));
                    ui.add_space(4.0);
                    let (urec, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                    icons::icon_arrow_up_down(ui.painter(), urec, true, t.muted);
                    ui.label(RichText::new(format_kbps_it(pv.net_up_kbps)).font(font_light(11.8)).color(t.sub));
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
            section_eyebrow(ui, t, "Collegamento");
            ui.add_space(12.0);

            group_row(
                ui,
                t,
                "Ricerca automatica sulla rete",
                "Trova la board automaticamente in Wi-Fi o tramite cavo USB",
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
                    "Nessuna board rilevata al momento",
                    "Verifica che la board sia accesa sulla stessa rete o premi Cerca di nuovo",
                    true,
                    |ui| {
                        if m3_button(ui, t, "Cerca di nuovo", BtnStyle::Tonal).clicked() {
                            if !self.demo_mode {
                                let _ = ipc_request(&json!({"op": "discover_now"}));
                                self.poll_daemon(false);
                            }
                            self.set_toast("Ricerca completata");
                        }
                    },
                );
            } else {
                for b in &self.snap.discovered {
                    let is_cur = b.all_addrs().iter().any(|a| {
                        a == &self.snap.active_target
                            || a.split(':').next().unwrap_or("") == active_ip
                    });
                    let mut desc = format!("{} ({})", link_label(&b.link), b.ip);
                    if let Some(first_alt) = b.alt.first() {
                        let aip = first_alt.split(':').next().unwrap_or(first_alt);
                        desc.push_str(&format!(
                            " — disponibile anche via {} ({})",
                            link_label(link_kind(aip)),
                            aip
                        ));
                    }
                    let tgt = format!("{}:{}", b.ip, b.port);
                    group_row(ui, t, &b.host, &desc, true, |ui| {
                        if self.snap.connected && is_cur {
                            status_chip(ui, t, t.ok, "Connessa");
                        } else if m3_button(ui, t, "Collega", BtnStyle::Tonal).clicked() {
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
                "Indirizzo manuale",
                "Usato se la ricerca automatica è spenta o su sottoreti diverse",
                false,
                |ui| {
                    if m3_button(ui, t, "Cerca di nuovo", BtnStyle::Tonal).clicked() {
                        if !self.demo_mode {
                            let _ = ipc_request(&json!({"op": "discover_now"}));
                            self.poll_daemon(false);
                        }
                        self.set_toast("Scansione LAN avviata");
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
            self.set_toast("Destinazione aggiornata");
        } else if pc_changed {
            self.sync_pc();
        }
    }

    // ==================== 1: BOARD (C6) ====================
    fn view_board(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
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
            Some((t.ok, format_uptime_it(bd.uptime_s)))
        } else if connected {
            Some((t.ok, "Connessa".into()))
        } else {
            Some((t.warm, "Board offline".into()))
        };
        self.page_header(
            ui,
            t,
            "Board",
            "STM32MP157F-DK2 sulla tua scrivania",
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
                    section_eyebrow(ui, t, "Dispositivo");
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
                    } else if bd.valid && active_link_label(&bd.iface, &bd.ip) == "Ethernet" {
                        format!("Ethernet · {}", bd.ip)
                    } else if bd.valid && bd.wifi_dbm != 0 {
                        let q = if bd.wifi_dbm >= -60 {
                            "segnale ottimo"
                        } else if bd.wifi_dbm >= -75 {
                            "segnale buono"
                        } else {
                            "segnale debole"
                        };
                        format!("Wi-Fi 2,4 GHz, {} ({} dBm)", q, bd.wifi_dbm)
                    } else if !active_target.is_empty() && connected {
                        format!("TCP {}", active_target)
                    } else {
                        "Non collegata".into()
                    };
                    ui.label(
                        RichText::new(format!("Firmware {} · {} · {}", fw_str, os_str, net_str))
                            .font(font_light(12.5))
                            .color(t.sub),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if m3_button(ui, t, "Riavvia pannello", BtnStyle::Tonal).clicked() {
                            if !self.demo_mode {
                                let _ = ipc_request(&json!({"op": "power_ctl", "mode": "restart_panel"}));
                            }
                            toast_msg = Some("Riavvio pannello inviato");
                        }
                        if m3_button(ui, t, "Riavvia board", BtnStyle::Text).clicked() {
                            if !self.demo_mode {
                                let _ = ipc_request(&json!({"op": "power_ctl", "mode": "reboot_board"}));
                            }
                            toast_msg = Some("Riavvio board avviato");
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
                    ui.label(RichText::new("CPU board").font(font_light(12.0)).color(t.sub));
                    let v = if bd.valid { format!("{} %", bd.cpu_pct) } else { "—".into() };
                    ui.label(RichText::new(v).font(font_xlight(24.0)).color(t.ink));
                });
                cols[1].vertical(|ui| {
                    ui.label(RichText::new("Temperatura SoC").font(font_light(12.0)).color(t.sub));
                    let v = if bd.valid && bd.soc_temp >= 0.0 {
                        format!("{:.0} °C", bd.soc_temp)
                    } else {
                        "—".into()
                    };
                    ui.label(RichText::new(v).font(font_xlight(24.0)).color(t.ink));
                });
                cols[2].vertical(|ui| {
                    ui.label(RichText::new("Memoria").font(font_light(12.0)).color(t.sub));
                    let v = if bd.valid && bd.ram_total_mb > 0 {
                        format!("{} / {} MB", bd.ram_used_mb, bd.ram_total_mb)
                    } else {
                        "—".into()
                    };
                    ui.label(RichText::new(v).font(font_xlight(24.0)).color(t.ink));
                });
                cols[3].vertical(|ui| {
                    ui.label(RichText::new("Schermo").font(font_light(12.0)).color(t.sub));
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
                format!("{} — la stessa dell'app sul PC", board_fw)
            } else if bd.valid {
                format!("{} — versione dell'app: {}", board_fw, bundled_ver)
            } else {
                format!("Versione app sul PC: {}", bundled_ver)
            };

            group_row(ui, t, "Versione installata", &fw_desc, true, |ui| {
                if up_to_date {
                    status_chip(ui, t, t.ok, "Aggiornata");
                } else if bd.valid {
                    status_chip(ui, t, t.warm, "Aggiornamento disponibile");
                } else {
                    status_chip(ui, t, t.muted, "In attesa board");
                }
            });

            let no_token = self.edit_cfg.lan_token.trim().is_empty();
            let ota_desc = if ota.state == "sending" || ota.state == "verifying" {
                ota.message.clone()
            } else if ota.state == "done" {
                "Firmware installato e verificato con SHA-256.".into()
            } else if ota.state == "error" {
                format!("Errore: {}", ota.message)
            } else if !bundled_avail {
                "Compila il firmware ARM per abilitare l'aggiornamento via rete".into()
            } else if no_token {
                "Per sicurezza serve il codice di sicurezza: impostalo nella pagina Sistema".into()
            } else {
                "Invia il firmware incluso nell'app e riavvia il pannello".into()
            };

            group_row(ui, t, "Installa firmware sulla board", &ota_desc, false, |ui| {
                let busy = ota.state == "sending" || ota.state == "verifying";
                if busy {
                    status_chip(ui, t, t.accent, &format!("{} %", ota.pct));
                } else if no_token && !self.demo_mode {
                    status_chip(ui, t, t.muted, "Serve il codice");
                } else if m3_button(ui, t, "Installa", BtnStyle::Tonal).clicked() {
                    if self.demo_mode {
                        toast_msg = Some("Demo: OTA pronto su board reale");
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
        if let Some(m) = toast_msg {
            self.set_toast(m);
        }
    }

    // ==================== 2: ASPETTO ====================
    fn view_appearance(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        self.page_header(
            ui,
            t,
            "Aspetto",
            "Tema, lingua e colore d'accento della board",
            None,
        );

        let mut changed = false;
        ui.columns(2, |cols| {
            glass_card(&mut cols[0], t, |ui| {
                section_eyebrow(ui, t, "Tema");
                ui.add_space(12.0);

                group_row(ui, t, "Modalità", "Automatico segue la modalità notte", true, |ui| {
                    changed |= m3_segmented(
                        ui,
                        t,
                        &mut self.edit_cfg.board.theme,
                        &[(0, "Chiaro"), (1, "Scuro"), (2, "Automatico")],
                    );
                });

                group_row(ui, t, "Lingua", "Testi della dashboard sulla board", true, |ui| {
                    changed |= m3_segmented(
                        ui,
                        t,
                        &mut self.edit_cfg.board.lang,
                        &[(0, "Italiano"), (1, "English")],
                    );
                });

                section_eyebrow(ui, t, "Colore d'accento");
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
                        if resp.on_hover_text(ACCENT_NAMES[idx]).clicked() {
                            self.edit_cfg.board.accent = idx as i32;
                            changed = true;
                        }
                    }
                });
                ui.add_space(6.0);
                let acc_idx = (self.edit_cfg.board.accent.clamp(0, 5)) as usize;
                ui.label(
                    RichText::new(format!("Selezionato: {}", ACCENT_NAMES[acc_idx]))
                        .font(font_light(12.0))
                        .color(t.sub),
                );
            });

            glass_card(&mut cols[1], t, |ui| {
                section_eyebrow(ui, t, "Anteprima");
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
                    RichText::new("Le modifiche arrivano sulla board in meno di un secondo.")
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
        self.page_header(
            ui,
            t,
            "Schermo",
            "Luminosità, modalità notte programmata, standby e tasto fisico",
            None,
        );

        let mut board_changed = false;
        let mut pc_changed = false;

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, "Luminosità");
            ui.add_space(8.0);

            group_row(
                ui,
                t,
                "Luminosità del pannello",
                "Regola la retroilluminazione hardware dello schermo da 4\"",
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
                "Ruota di 180°",
                "Capovolge l'immagine se il cavo di alimentazione esce dal lato opposto",
                false,
                |ui| {
                    board_changed |= m3_switch(ui, t, &mut self.edit_cfg.board.flip_180);
                },
            );
        });

        ui.add_space(10.0);

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, "Modalità notte");
            ui.add_space(8.0);

            group_row(
                ui,
                t,
                "Attiva a orario",
                "Riduce la luminosità e passa al tema scuro nella fascia notturna",
                true,
                |ui| {
                    board_changed |= m3_switch(ui, t, &mut self.edit_cfg.board.night_enabled);
                },
            );

            group_row(
                ui,
                t,
                "Orario",
                "Formato 24 h (es. 23:00 -> 07:00), basato sull'ora del PC",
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
                "Luminosità di notte",
                "Livello applicato automaticamente nella fascia notturna",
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
            section_eyebrow(ui, t, "Standby e tasti");
            ui.add_space(8.0);

            group_row(
                ui,
                t,
                "Orologio dopo inattività",
                "Passa automaticamente all'orologio ambient quando nessuno tocca lo schermo",
                true,
                |ui| {
                    board_changed |= m3_segmented(
                        ui,
                        t,
                        &mut self.edit_cfg.board.auto_ambient,
                        &[(0, "Mai"), (1, "5 min"), (2, "15 min"), (3, "Senza PC")],
                    );
                },
            );

            group_row(
                ui,
                t,
                "Quando blocchi il PC (Win+L)",
                "Allinea lo stato dello schermo della board alla sessione di Windows",
                true,
                |ui| {
                    pc_changed |= m3_segmented(
                        ui,
                        t,
                        &mut self.edit_cfg.pc_power_sync,
                        &[(0, "Niente"), (1, "Orologio"), (2, "Spento")],
                    );
                },
            );

            let mut u1 = if self.edit_cfg.board.user1_mic { 1 } else { 0 };
            group_row(
                ui,
                t,
                "Tasto fisico USER1 sulla board",
                "Scegli se silenziare l'audio principale o il microfono predefinito",
                false,
                |ui| {
                    if m3_segmented(
                        ui,
                        t,
                        &mut u1,
                        &[(0, "Muto Master"), (1, "Muto microfono")],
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
        self.page_header(
            ui,
            t,
            "Meteo",
            "Previsioni Open-Meteo per la località scelta",
            None,
        );

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, "Località attiva");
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
                            loc_sub.push_str(&format!(" · {:.2}°, {:.2}°", la, lo));
                        } else {
                            loc_sub = format!("{:.2}°, {:.2}°", la, lo);
                        }
                    }
                    if loc_sub.is_empty() {
                        loc_sub = "Coordinate risolte automaticamente".into();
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
            section_eyebrow(ui, t, "Cambia località");
            ui.add_space(12.0);

            let mut do_search = false;
            ui.horizontal(|ui| {
                let (lrec, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                icons::icon_search(ui.painter(), lrec, t.sub);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.city_query)
                        .hint_text("Cerca città (es. Catania, Acireale, Milano...)")
                        .desired_width((ui.available_width() - 120.0).max(200.0))
                        .margin(egui::Margin::symmetric(12.0, 8.0)),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    do_search = true;
                }
                if m3_button(ui, t, "Cerca", BtnStyle::Tonal).clicked() {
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
                    let desc = if c.admin1.is_empty() {
                        format!("{} ({:.2}°, {:.2}°)", c.country, c.latitude, c.longitude)
                    } else {
                        format!(
                            "{}, {} ({:.2}°, {:.2}°)",
                            c.admin1, c.country, c.latitude, c.longitude
                        )
                    };
                    let is_cur = c.name.eq_ignore_ascii_case(&self.edit_cfg.city)
                        && self
                            .edit_cfg
                            .city_lat
                            .map(|la| (la - c.latitude).abs() < 0.05)
                            .unwrap_or(false);
                    group_row(ui, t, &c.name, &desc, i + 1 < total, |ui| {
                        if is_cur {
                            status_chip(ui, t, t.ok, "Attiva");
                        } else if m3_button(ui, t, "Scegli", BtnStyle::Tonal).clicked() {
                            picked = Some(c.clone());
                        }
                    });
                }
                if let Some(c) = picked {
                    self.edit_cfg.set_city_from(&c);
                    self.sync_pc();
                    self.set_toast(format!("Meteo impostato su {}", c.name));
                }
            }

            ui.add_space(10.0);
            ui.label(
                RichText::new("La località viene salvata con le sue coordinate: niente più omonimi sbagliati.")
                    .font(font_light(12.0))
                    .color(t.muted),
            );
        });
    }

    // ==================== 5: AZIONI (SHORTCUTS 4x2 + ICONA PICKER) ====================
    fn view_actions(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        self.page_header(
            ui,
            t,
            "Azioni",
            "Le 8 tessere nella schermata Shortcuts della board",
            None,
        );

        let mut do_save = false;
        let mut test_id: Option<String> = None;
        let snap_cfg = self.edit_cfg.clone();

        ui.columns(2, |cols| {
            // Colonna sinistra: griglia 4x2 selezionabile
            glass_card(&mut cols[0], t, |ui| {
                section_eyebrow(ui, t, "Tessere sulla board");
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
                section_eyebrow(ui, t, &format!("Tessera {}", sel_idx + 1));
                ui.add_space(12.0);

                if let Some(sc) = self.edit_cfg.shortcuts.get_mut(sel_idx) {
                    group_row(ui, t, "Etichetta", "", true, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut sc.title)
                                .desired_width(180.0)
                                .margin(egui::Margin::symmetric(10.0, 6.0)),
                        );
                    });

                    ui.label(RichText::new("Icona").font(font_light(13.5)).color(t.ink));
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                        for (iname, ilbl) in icons::SHORTCUT_ICONS {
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
                            if resp.on_hover_text(ilbl).clicked() {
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
                    group_row(ui, t, "Tipo", "", true, |ui| {
                        if m3_segmented(
                            ui,
                            t,
                            &mut kind_idx,
                            &[(0, "Sito web"), (1, "App"), (2, "Sistema")],
                        ) {
                            match kind_idx {
                                1 => {
                                    sc.kind = "app".into();
                                    sc.sub = "App".into();
                                }
                                2 => {
                                    sc.kind = "sys".into();
                                    sc.sub = "Sistema".into();
                                    if !SYS_ACTIONS.iter().any(|(k, _)| *k == sc.target) {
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
                        "sys" => "Azione di sistema",
                        "app" => "Percorso applicazione",
                        _ => "Indirizzo",
                    };
                    group_row(ui, t, dest_lbl, "", false, |ui| {
                        if sc.kind == "sys" {
                            let cur_lbl = SYS_ACTIONS
                                .iter()
                                .find(|(k, _)| *k == sc.target)
                                .map(|(_, l)| *l)
                                .unwrap_or("Muto / Attivo Audio Master");
                            egui::ComboBox::from_id_salt("sc_sys_picker")
                                .width(205.0)
                                .selected_text(cur_lbl)
                                .show_ui(ui, |ui| {
                                    for (k, lbl) in SYS_ACTIONS {
                                        ui.selectable_value(&mut sc.target, k.into(), lbl);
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
                            if m3_button(ui, t, "Salva", BtnStyle::Filled).clicked() {
                                do_save = true;
                            }
                            ui.add_space(6.0);
                            if m3_button(ui, t, "Prova sul PC", BtnStyle::Text).clicked() {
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
            self.set_toast("Azione eseguita");
        }
        if do_save {
            self.sync_pc();
            self.set_toast("Tessere salvate");
        }
    }

    // ==================== 6: GAMING (C1) ====================
    fn view_gaming(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        let gm = &self.snap.preview.gaming;
        let rtss_chip = if gm.rtss {
            Some((t.ok, "RivaTuner attivo".into()))
        } else {
            Some((t.warm, "RivaTuner non rilevato".into()))
        };
        self.page_header(
            ui,
            t,
            "Gaming",
            "Contatore FPS e comportamento della board mentre giochi",
            rtss_chip,
        );

        let mut board_changed = false;
        ui.columns(2, |cols| {
            glass_card(&mut cols[0], t, |ui| {
                section_eyebrow(ui, t, "Schermata Gaming");
                ui.add_space(12.0);

                group_row(
                    ui,
                    t,
                    "Apri quando parte un gioco",
                    "Passa automaticamente alla schermata Gaming e torna indietro quando chiudi",
                    true,
                    |ui| {
                        board_changed |= m3_switch(ui, t, &mut self.edit_cfg.board.gaming_auto_open);
                    },
                );

                group_row(
                    ui,
                    t,
                    "Luminosità piena in gioco",
                    "Tiene il pannello al 100% durante una partita, anche di notte",
                    true,
                    |ui| {
                        board_changed |=
                            m3_switch(ui, t, &mut self.edit_cfg.board.gaming_full_bright);
                    },
                );

                group_row(
                    ui,
                    t,
                    "Media FPS su",
                    "Finestra temporale usata per FPS medi e 1% low",
                    true,
                    |ui| {
                        board_changed |= m3_segmented(
                            ui,
                            t,
                            &mut self.edit_cfg.board.gaming_fps_window,
                            &[(0, "5 s"), (1, "30 s"), (2, "Sessione")],
                        );
                    },
                );

                ui.label(
                    RichText::new("I frame al secondo arrivano da RivaTuner Statistics Server (già incluso in MSI Afterburner): solo lettura, nessun permesso di amministratore.")
                        .font(font_light(12.0))
                        .color(t.muted),
                );
            });

            glass_card(&mut cols[1], t, |ui| {
                section_eyebrow(ui, t, "Ora in gioco");
                ui.add_space(12.0);

                if gm.active {
                    let fps_str = if gm.rtss && gm.fps > 0 {
                        format!("{} FPS · 1% low {}", gm.fps, gm.fps_low1)
                    } else {
                        "Gioco attivo".into()
                    };
                    ui.label(RichText::new(fps_str).font(font_xlight(28.0)).color(t.ink));
                    let mins = gm.session_s / 60;
                    let dur_str = if mins >= 60 {
                        format!("da {} h {} min", mins / 60, mins % 60)
                    } else {
                        format!("da {} min", mins.max(1))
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
                            format!("Frametime {} ms", fmt_comma(gm.frametime_ms, 1))
                        } else {
                            "RivaTuner non attivo per questo gioco".into()
                        };
                        ui.label(RichText::new(ft_txt).font(font_light(13.0)).color(t.ink));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if gm.fps_avg > 0 {
                                ui.label(
                                    RichText::new(format!("Media {} fps", gm.fps_avg))
                                        .font(font_light(12.5))
                                        .color(t.sub),
                                );
                            }
                        });
                    });
                } else {
                    ui.add_space(32.0);
                    ui.label(
                        RichText::new("Nessun gioco in primo piano")
                            .font(font_light(16.0))
                            .color(t.ink),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Avvia un gioco: se \"Apri quando parte un gioco\" è attivo, la board passerà automaticamente alla schermata Gaming.")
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
        self.page_header(
            ui,
            t,
            "Sistema",
            "Frequenza dei dati, avvio con Windows e sicurezza",
            None,
        );

        let mut board_changed = false;
        let mut pc_changed = false;

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, "Sensori");
            ui.add_space(12.0);

            group_row(
                ui,
                t,
                "Aggiornamento dati",
                "Frequenza di invio della telemetria verso la board",
                true,
                |ui| {
                    board_changed |= m3_segmented(
                        ui,
                        t,
                        &mut self.edit_cfg.board.interval_idx,
                        &[(0, "0,5 s"), (1, "1 s"), (2, "2 s")],
                    );
                },
            );

            group_row(
                ui,
                t,
                "Avviso temperatura",
                "Evidenzia in arancio CPU e GPU al superamento della soglia",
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

            group_row(
                ui,
                t,
                "Temperatura CPU",
                "Usa PawnIO tramite attività pianificata (solo una richiesta UAC iniziale); off consigliato con alcuni anti-cheat",
                false,
                |ui| {
                    board_changed |= m3_switch(ui, t, &mut self.edit_cfg.cpu_temp);
                },
            );
        });

        ui.add_space(14.0);

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, "Avvio e sicurezza");
            ui.add_space(12.0);

            group_row(
                ui,
                t,
                "Avvia con Windows",
                "Esegue l'agent in background nella barra di sistema",
                true,
                |ui| {
                    pc_changed |= m3_switch(ui, t, &mut self.edit_autostart);
                },
            );

            let mut gen_tok = false;
            let mut apply_tok = false;
            group_row(
                ui,
                t,
                "Codice di sicurezza",
                "Protegge i comandi sulla rete locale; obbligatorio per aggiornare il firmware",
                false,
                |ui| {
                    if m3_button(ui, t, "Genera", BtnStyle::Tonal).clicked() {
                        gen_tok = true;
                    }
                    ui.add_space(4.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.edit_cfg.lan_token)
                            .hint_text("Nessuno")
                            .desired_width(120.0)
                            .margin(egui::Margin::symmetric(10.0, 6.0)),
                    );
                    if resp.lost_focus() {
                        apply_tok = true;
                    }
                },
            );
            if gen_tok {
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_nanos() ^ (d.as_secs() as u32))
                    .unwrap_or(0x9E3779B9);
                self.edit_cfg.lan_token = format!("DP-{:06X}", nanos & 0xFFFFFF);
                pc_changed = true;
            }
            if apply_tok {
                pc_changed = true;
            }
        });

        ui.add_space(14.0);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Desk Panel {}", env!("CARGO_PKG_VERSION")))
                    .font(font_light(12.5))
                    .color(t.muted),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if m3_button(ui, t, "Esci da Desk Panel", BtnStyle::Text).clicked() && !self.demo_mode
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
                    });
            });

        // Esportazione screenshot (--dump-ui <percorso.png> [--dark] [--page N] [--demo])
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
    demo_mode: bool,
) {
    let start_dark = if dump_path.is_some() {
        force_dark
    } else {
        force_dark || detect_windows_dark_theme()
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Desk Panel — Impostazioni")
            .with_inner_size([1120.0, 720.0])
            .with_min_inner_size([960.0, 640.0]),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "Desk Panel — Impostazioni",
        options,
        Box::new(move |cc| {
            install_app_fonts(&cc.egui_ctx);
            Ok(Box::new(DesktopPanelApp::new(
                dump_path,
                start_dark,
                start_page,
                demo_mode,
            )))
        }),
    );
}
