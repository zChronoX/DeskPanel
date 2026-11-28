pub mod icons;
pub mod theme;

use crate::config::{AgentConfig, DaemonSnapshot, DiscoveredBoard};
use crate::daemon::ipc_request;
use crate::weather::CitySearchResult;
use theme::{
    apply_base_visuals, font_med, font_semi, glass_button, glass_card, glass_slider_i32,
    glass_switch, install_inter_fonts, paint_liquid_backdrop, section_eyebrow, segmented_pills,
    thin_divider, GlassTheme,
};

use eframe::egui::{self, Align, Color32, Layout, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2};
use serde_json::json;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(PartialEq, Eq, Clone, Copy)]
enum NavPage {
    Overview = 0,
    Display = 1,
    Weather = 2,
    Shortcuts = 3,
    System = 4,
}

const ACCENT_PALETTES: [(&str, Color32); 6] = [
    ("Ghiaccio", Color32::from_rgb(0x0A, 0x6C, 0xF0)),
    ("Salvia", Color32::from_rgb(0x0E, 0x8A, 0x65)),
    ("Ambra", Color32::from_rgb(0xD9, 0x77, 0x14)),
    ("Lavanda", Color32::from_rgb(0x63, 0x4E, 0xE8)),
    ("Grafite", Color32::from_rgb(0x47, 0x58, 0x6E)),
    ("Borgogna", Color32::from_rgb(0xA6, 0x24, 0x52)),
];

const SYS_ACTIONS: [(&str, &str); 6] = [
    ("mute_master", "Muto / Attivo Audio Master"),
    ("play_pause", "Play / Pausa Sessione Media"),
    ("screenclip", "Cattura Schermo (Win+Shift+S)"),
    ("sound_win", "Mixer Volume App Windows"),
    ("lock_pc", "Blocca Sessione Windows"),
    ("taskmgr", "Apri Gestione Attività"),
];

struct DesktopPanelApp {
    page: NavPage,
    dark_ui: bool,
    snap: DaemonSnapshot,
    edit_cfg: AgentConfig,
    edit_autostart: bool,
    initialized: bool,

    cpu_hist: VecDeque<f32>,
    gpu_hist: VecDeque<f32>,

    city_query: String,
    city_results: Vec<CitySearchResult>,
    toast: Option<(String, Instant)>,
    last_poll: Instant,

    dump_path: Option<PathBuf>,
    dump_frames: u32,
    dump_requested: bool,
}

impl DesktopPanelApp {
    fn new(dump_path: Option<PathBuf>) -> Self {
        let mut cpu_hist = VecDeque::with_capacity(24);
        let mut gpu_hist = VecDeque::with_capacity(24);
        for i in 0..20 {
            cpu_hist.push_back(16.0 + 9.0 * ((i as f32 * 0.45).sin()));
            gpu_hist.push_back(12.0 + 7.0 * ((i as f32 * 0.35).cos()));
        }

        let mut s = Self {
            page: NavPage::Overview,
            dark_ui: false,
            snap: DaemonSnapshot::default(),
            edit_cfg: AgentConfig::default(),
            edit_autostart: false,
            initialized: false,
            cpu_hist,
            gpu_hist,
            city_query: String::new(),
            city_results: Vec::new(),
            toast: None,
            last_poll: Instant::now() - Duration::from_secs(10),
            dump_path,
            dump_frames: 0,
            dump_requested: false,
        };
        s.poll_daemon(true);
        s
    }

    fn poll_daemon(&mut self, force_init: bool) {
        if let Some(resp) = ipc_request(&json!({"op": "get_snapshot"})) {
            if let Some(s_val) = resp.get("snapshot") {
                if let Ok(s) = serde_json::from_value::<DaemonSnapshot>(s_val.clone()) {
                    if !self.initialized || force_init {
                        self.edit_cfg = s.cfg.clone();
                        self.edit_autostart = s.autostart;
                        self.city_query = s.cfg.city.clone();
                        self.initialized = true;
                    } else {
                        self.edit_cfg.board = s.cfg.board.clone();
                        self.edit_cfg.cpu_temp = s.cfg.cpu_temp;
                    }
                    if self.cpu_hist.len() >= 24 {
                        self.cpu_hist.pop_front();
                    }
                    self.cpu_hist.push_back(s.preview.cpu_load);

                    if self.gpu_hist.len() >= 24 {
                        self.gpu_hist.pop_front();
                    }
                    self.gpu_hist.push_back(s.preview.gpu_load.unwrap_or(0) as f32);

                    self.snap = s;
                }
            }
        }
    }

    fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn sync_board(&mut self) {
        let _ = ipc_request(&json!({
            "op": "push_board_cfg",
            "board": self.edit_cfg.board,
            "cpu_temp": self.edit_cfg.cpu_temp,
        }));
        self.notify("Sincronizzato con il display MP157");
    }

    fn sync_pc(&mut self) {
        let _ = ipc_request(&json!({
            "op": "update_pc_cfg",
            "cfg": self.edit_cfg,
            "autostart": self.edit_autostart,
        }));
        self.notify("Configurazione salvata");
        self.poll_daemon(false);
    }

    fn render_sidebar(&mut self, ctx: &egui::Context, t: &GlassTheme) {
        egui::SidePanel::left("liquid_sidebar")
            .resizable(false)
            .exact_width(234.0)
            .frame(
                egui::Frame::none()
                    .fill(t.sidebar_fill)
                    .stroke(Stroke::new(1.0_f32, t.card_border))
                    .inner_margin(egui::Margin::symmetric(16.0, 22.0)),
            )
            .show(ctx, |ui| {
                // Brand Header
                ui.horizontal(|ui| {
                    let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                    icons::draw_brand_mark(
                        ui.painter(),
                        logo_rect,
                        t.accent,
                        Color32::from_rgb(0x38, 0x98, 0xFF),
                    );
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(RichText::new("Desk Panel").font(font_semi(16.5)).color(t.ink));
                        ui.label(
                            RichText::new("STM32MP157F-DK2")
                                .font(font_med(11.0))
                                .color(t.muted),
                        );
                    });
                });

                ui.add_space(26.0);
                section_eyebrow(ui, t, "Impostazioni");
                ui.add_space(8.0);

                let nav_items: [(NavPage, &str, Option<&str>); 5] = [
                    (NavPage::Overview, "Panoramica & Rete", None),
                    (NavPage::Display, "Display & Aspetto", None),
                    (NavPage::Weather, "Città & Meteo", None),
                    (NavPage::Shortcuts, "Shortcuts Rapidi", Some("8")),
                    (NavPage::System, "Sistema & Sensori", None),
                ];

                ui.spacing_mut().item_spacing.y = 4.0;
                for (nav, label, badge) in nav_items {
                    let active = self.page == nav;
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
                    if resp.clicked() {
                        self.page = nav;
                    }

                    let p = ui.painter();
                    if active {
                        let sh_rect = rect.translate(Vec2::new(0.0, 3.0));
                        p.rect_filled(
                            sh_rect,
                            Rounding::same(11.0),
                            Color32::from_rgba_unmultiplied(18, 52, 96, if t.dark { 70 } else { 18 }),
                        );
                        p.rect(
                            rect,
                            Rounding::same(11.0),
                            t.sidebar_active,
                            Stroke::new(1.0_f32, t.card_border),
                        );
                    } else if resp.hovered() {
                        p.rect_filled(
                            rect,
                            Rounding::same(11.0),
                            Color32::from_rgba_unmultiplied(255, 255, 255, if t.dark { 18 } else { 115 }),
                        );
                    }

                    let ic_col = if active { t.accent } else { t.sub };
                    let ic_rect = Rect::from_center_size(
                        Pos2::new(rect.left() + 21.0, rect.center().y),
                        Vec2::splat(18.0),
                    );
                    match nav {
                        NavPage::Overview => icons::icon_grid(p, ic_rect, ic_col),
                        NavPage::Display => icons::icon_sliders(p, ic_rect, ic_col),
                        NavPage::Weather => icons::icon_weather(p, ic_rect, ic_col),
                        NavPage::Shortcuts => icons::icon_bolt(p, ic_rect, ic_col),
                        NavPage::System => icons::icon_chip(p, ic_rect, ic_col),
                    }

                    let txt_font = if active { font_semi(13.2) } else { font_med(13.2) };
                    let txt_col = if active { t.ink } else { t.sub };
                    let galley = p.layout_no_wrap(label.to_owned(), txt_font, txt_col);
                    p.galley(
                        Pos2::new(rect.left() + 40.0, rect.center().y - galley.size().y * 0.5),
                        galley,
                        txt_col,
                    );

                    if let Some(b_txt) = badge {
                        let b_rect = Rect::from_center_size(
                            Pos2::new(rect.right() - 20.0, rect.center().y),
                            Vec2::new(22.0, 18.0),
                        );
                        p.rect_filled(b_rect, Rounding::same(9.0), t.accent_soft);
                        let bg = p.layout_no_wrap(b_txt.to_owned(), font_semi(10.5), t.accent);
                        p.galley(
                            Pos2::new(
                                b_rect.center().x - bg.size().x * 0.5,
                                b_rect.center().y - bg.size().y * 0.5,
                            ),
                            bg,
                            t.accent,
                        );
                    }
                }

                // Footer compatto ancorato in fondo alla sidebar
                let footer_h = 58.0;
                let spacer = (ui.available_height() - footer_h).max(14.0);
                ui.add_space(spacer);

                let (f_rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), footer_h), Sense::hover());
                let p = ui.painter();
                p.rect(
                    f_rect,
                    Rounding::same(13.0),
                    t.card_fill,
                    Stroke::new(1.0_f32, t.card_border),
                );
                let (dot_c, st_title) = if self.snap.connected {
                    (t.ok, "Board Connessa")
                } else {
                    (t.warm, "In attesa della Board")
                };
                let dot_pos = Pos2::new(f_rect.left() + 18.0, f_rect.top() + 20.0);
                p.circle_filled(dot_pos, 4.2, dot_c);
                let g_title = p.layout_no_wrap(st_title.to_owned(), font_semi(12.5), t.ink);
                p.galley(
                    Pos2::new(f_rect.left() + 29.0, dot_pos.y - g_title.size().y * 0.5),
                    g_title,
                    t.ink,
                );
                let g_sub = p.layout_no_wrap(
                    self.snap.active_target.clone(),
                    egui::FontId::proportional(11.5),
                    t.sub,
                );
                p.galley(Pos2::new(f_rect.left() + 15.0, f_rect.top() + 33.0), g_sub, t.sub);
            });
    }

    fn page_header(&mut self, ui: &mut egui::Ui, t: &GlassTheme, title: &str, subtitle: &str) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(title).font(font_semi(21.0)).color(t.ink));
                ui.label(RichText::new(subtitle).size(12.8).color(t.sub));
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut ui_mode = if self.dark_ui { 1 } else { 0 };
                if segmented_pills(ui, t, &mut ui_mode, &[(0, "Chiaro"), (1, "Scuro")]) {
                    self.dark_ui = ui_mode == 1;
                }
                if let Some((ref msg, ts)) = self.toast {
                    if ts.elapsed() < Duration::from_millis(2600) {
                        ui.add_space(10.0);
                        let g = ui.painter().layout_no_wrap(msg.clone(), font_med(12.0), t.ok);
                        let (tr, _) =
                            ui.allocate_exact_size(Vec2::new(g.size().x + 22.0, 29.0), Sense::hover());
                        ui.painter().rect_filled(
                            tr,
                            Rounding::same(10.0),
                            Color32::from_rgba_unmultiplied(18, 148, 88, 26),
                        );
                        ui.painter().galley(
                            Pos2::new(
                                tr.center().x - g.size().x * 0.5,
                                tr.center().y - g.size().y * 0.5,
                            ),
                            g,
                            t.ok,
                        );
                    }
                }
            });
        });
        ui.add_space(16.0);
    }

    fn view_overview(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        self.page_header(
            ui,
            t,
            "Panoramica & Rete",
            "Telemetria in tempo reale e collegamento automatico Powerline Ethernet / Wi-Fi",
        );

        // 3 Mini-Card KPI in alto (griglia a 3 colonne esatte in stile Liquid Glass)
        let pv = self.snap.preview.clone();
        ui.columns(3, |cols| {
            // KPI 1: CPU
            glass_card(&mut cols[0], t, |ui| {
                section_eyebrow(ui, t, "Processore");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.label(
                            RichText::new(format!("{:.0}%", pv.cpu_load))
                                .font(font_semi(24.0))
                                .color(t.ink),
                        );
                        let ct = pv
                            .cpu_temp
                            .map(|c| format!("{:.0}°C · PawnIO", c))
                            .unwrap_or_else(|| format!("RAM {:.1} GB", pv.ram_used_gb));
                        ui.label(RichText::new(ct).size(12.0).color(t.sub));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (sr, _) = ui.allocate_exact_size(Vec2::new(68.0, 28.0), Sense::hover());
                        let vals: Vec<f32> = self.cpu_hist.iter().copied().collect();
                        icons::draw_sparkline(ui.painter(), sr, &vals, t.accent);
                    });
                });
            });

            // KPI 2: GPU
            glass_card(&mut cols[1], t, |ui| {
                section_eyebrow(ui, t, "Scheda Video");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        let gl = pv.gpu_load.map(|v| format!("{}%", v)).unwrap_or_else(|| "—".into());
                        ui.label(RichText::new(gl).font(font_semi(24.0)).color(t.ink));
                        let gt = pv
                            .gpu_temp
                            .map(|c| format!("{}°C · Attiva", c))
                            .unwrap_or_else(|| "NVML".into());
                        ui.label(RichText::new(gt).size(12.0).color(t.ok));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (sr, _) = ui.allocate_exact_size(Vec2::new(68.0, 28.0), Sense::hover());
                        let vals: Vec<f32> = self.gpu_hist.iter().copied().collect();
                        icons::draw_sparkline(ui.painter(), sr, &vals, t.ok);
                    });
                });
            });

            // KPI 3: Rete & Meteo
            glass_card(&mut cols[2], t, |ui| {
                section_eyebrow(ui, t, "Rete & Meteo");
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    let ping_txt = pv
                        .ping_ms
                        .map(|ms| format!("{} ms", ms))
                        .unwrap_or_else(|| "— ms".into());
                    ui.label(RichText::new(ping_txt).font(font_semi(24.0)).color(t.ink));
                    let wx_txt = if pv.weather_summary.is_empty() {
                        self.edit_cfg.city.clone()
                    } else {
                        pv.weather_summary.clone()
                    };
                    ui.label(RichText::new(wx_txt).size(12.0).color(t.sub));
                });
            });
        });

        ui.add_space(16.0);

        // Card Collegamento Board Wi-Fi / LAN
        glass_card(ui, t, |ui| {
            ui.set_width(ui.available_width());
            section_eyebrow(ui, t, "Connessione alla STM32MP157F-DK2");
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Auto-Discovery sulla rete locale (UDP :7777)")
                            .font(font_med(14.0))
                            .color(t.ink),
                    );
                    ui.label(
                        RichText::new("Trova in automatico l'IP della board in Wi-Fi attraverso il Powerline")
                            .size(12.0)
                            .color(t.sub),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if glass_switch(ui, t, &mut self.edit_cfg.auto_discover) {
                        self.sync_pc();
                    }
                });
            });

            thin_divider(ui, t);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Indirizzo Board:").font(font_med(13.2)).color(t.ink));
                ui.add_space(8.0);
                ui.add_enabled(
                    !self.edit_cfg.auto_discover,
                    egui::TextEdit::singleline(&mut self.edit_cfg.board_target)
                        .desired_width(180.0)
                        .margin(egui::Margin::symmetric(10.0, 6.0)),
                );
                if !self.edit_cfg.auto_discover && glass_button(ui, t, "Applica IP", false).clicked() {
                    self.sync_pc();
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if glass_button(ui, t, "Scansiona rete Wi-Fi", true).clicked() {
                        if let Some(resp) = ipc_request(&json!({"op": "discover_now"})) {
                            if let Some(arr) = resp.get("boards") {
                                if let Ok(found) =
                                    serde_json::from_value::<Vec<DiscoveredBoard>>(arr.clone())
                                {
                                    let n = found.len();
                                    self.snap.discovered = found;
                                    self.notify(if n > 0 {
                                        format!("Rilevati {} dispositivi Desk Panel", n)
                                    } else {
                                        "Nessun dispositivo rilevato al momento".into()
                                    });
                                }
                            }
                        }
                    }
                });
            });

            if !self.snap.discovered.is_empty() {
                ui.add_space(12.0);
                for b in self.snap.discovered.clone() {
                    egui::Frame::none()
                        .fill(t.input_fill)
                        .stroke(Stroke::new(1.0_f32, t.divider))
                        .rounding(Rounding::same(11.0))
                        .inner_margin(egui::Margin::symmetric(14.0, 9.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (ir, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                                icons::icon_wifi(ui.painter(), ir, t.accent);
                                let kind = if b.ip == "127.0.0.1" {
                                    "Simulatore locale"
                                } else {
                                    "Rete LAN / Wi-Fi"
                                };
                                ui.label(
                                    RichText::new(format!("{}  ·  {}:{}", b.host, b.ip, b.port))
                                        .font(font_semi(13.0))
                                        .color(t.ink),
                                );
                                ui.label(RichText::new(kind).size(12.0).color(t.muted));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if glass_button(ui, t, "Usa questo", false).clicked() {
                                        self.edit_cfg.board_target = format!("{}:{}", b.ip, b.port);
                                        self.sync_pc();
                                    }
                                });
                            });
                        });
                    ui.add_space(6.0);
                }
            }

            thin_divider(ui, t);

            // Codice di pairing LAN opzionale (per reti condivise)
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Codice di Sicurezza LAN (Opzionale)")
                            .font(font_med(13.5))
                            .color(t.ink),
                    );
                    ui.label(
                        RichText::new("Protegge shortcuts e audio su Wi-Fi condivise · vuoto = accesso libero")
                            .size(11.8)
                            .color(t.sub),
                    );
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if glass_button(ui, t, "Applica", false).clicked() {
                        self.sync_pc();
                    }
                    if glass_button(ui, t, "Genera", false).clicked() {
                        let nanos = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.subsec_nanos() ^ (d.as_secs() as u32))
                            .unwrap_or(0x9E3779B9);
                        self.edit_cfg.lan_token = format!("DP-{:06X}", nanos & 0xFFFFFF);
                        self.sync_pc();
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut self.edit_cfg.lan_token)
                            .hint_text("Libero")
                            .desired_width(105.0)
                            .margin(egui::Margin::symmetric(8.0, 5.0)),
                    );
                });
            });
        });
    }

    fn view_display(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        self.page_header(
            ui,
            t,
            "Display & Aspetto",
            "Personalizza in tempo reale il tema Liquid Glass, i colori e la luminosità della board",
        );

        let mut changed = false;

        glass_card(ui, t, |ui| {
            ui.set_width(ui.available_width());
            section_eyebrow(ui, t, "Stile Visivo e Palette");
            ui.add_space(10.0);

            // Riga Tema
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Tema della Dashboard").font(font_med(14.0)).color(t.ink));
                    ui.label(RichText::new("Passa tra vetro ghiaccio chiaro e ossidiana scura").size(12.0).color(t.sub));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    changed |= segmented_pills(
                        ui,
                        t,
                        &mut self.edit_cfg.board.theme,
                        &[(0, "Chiaro"), (1, "Scuro")],
                    );
                });
            });

            thin_divider(ui, t);

            // Riga Lingua
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Lingua Interfaccia Board").font(font_med(14.0)).color(t.ink));
                    ui.label(RichText::new("Formatta date, meteo ed etichette sullo schermo 4\"").size(12.0).color(t.sub));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    changed |= segmented_pills(
                        ui,
                        t,
                        &mut self.edit_cfg.board.lang,
                        &[(0, "Italiano"), (1, "English")],
                    );
                });
            });

            thin_divider(ui, t);

            // Riga Palette Accenti (6 cerchi reali con anello attivo)
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Colore Accento").font(font_med(14.0)).color(t.ink));
                    let cur_name = ACCENT_PALETTES
                        .get(self.edit_cfg.board.accent.clamp(0, 5) as usize)
                        .map(|p| p.0)
                        .unwrap_or("Ghiaccio");
                    ui.label(RichText::new(format!("Selezionato: {}", cur_name)).size(12.0).color(t.accent));
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    for (idx, (_name, col)) in ACCENT_PALETTES.iter().enumerate().rev() {
                        let sel = self.edit_cfg.board.accent == idx as i32;
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                        if resp.clicked() {
                            self.edit_cfg.board.accent = idx as i32;
                            changed = true;
                        }
                        let p = ui.painter();
                        if sel {
                            p.circle_stroke(r.center(), 14.5, Stroke::new(2.0_f32, *col));
                            p.circle_filled(r.center(), 10.5, *col);
                        } else {
                            let rad = if resp.hovered() { 12.0 } else { 11.0 };
                            p.circle_filled(r.center(), rad, *col);
                            p.circle_stroke(
                                r.center(),
                                rad,
                                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 160)),
                            );
                        }
                    }
                });
            });
        });

        ui.add_space(16.0);

        glass_card(ui, t, |ui| {
            ui.set_width(ui.available_width());
            section_eyebrow(ui, t, "Pannello MIPI-DSI 800×480 e Risparmio Energetico");
            ui.add_space(10.0);

            // Luminosita'
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Luminosità Schermo").font(font_med(14.0)).color(t.ink));
                    ui.label(
                        RichText::new(format!("Retroilluminazione attuale: {}%", self.edit_cfg.board.brightness))
                            .size(12.0)
                            .color(t.sub),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    changed |= glass_slider_i32(ui, t, &mut self.edit_cfg.board.brightness, 20..=100, 240.0);
                });
            });

            thin_divider(ui, t);

            // StandBy Auto
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Orologio StandBy Automatico").font(font_med(14.0)).color(t.ink));
                    ui.label(RichText::new("Attenua il display mostrando l'orologio notturno").size(12.0).color(t.sub));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    changed |= segmented_pills(
                        ui,
                        t,
                        &mut self.edit_cfg.board.auto_ambient,
                        &[(0, "Mai"), (1, "5 min"), (2, "15 min"), (3, "No PC")],
                    );
                });
            });

            thin_divider(ui, t);

            // Soglia Temperatura & Campionamento
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Soglia Allerta Temperatura").font(font_med(14.0)).color(t.ink));
                    ui.label(RichText::new("Colora l'arco CPU/GPU in ambra oltre la soglia").size(12.0).color(t.sub));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    changed |= segmented_pills(
                        ui,
                        t,
                        &mut self.edit_cfg.board.warn_temp_c,
                        &[(75, "75°C"), (80, "80°C"), (85, "85°C")],
                    );
                });
            });

            thin_divider(ui, t);

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Frequenza Aggiornamento").font(font_med(14.0)).color(t.ink));
                    ui.label(RichText::new("Intervallo di invio telemetria dal PC alla scheda").size(12.0).color(t.sub));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    changed |= segmented_pills(
                        ui,
                        t,
                        &mut self.edit_cfg.board.interval_idx,
                        &[(0, "0.5 s"), (1, "1.0 s"), (2, "2.0 s")],
                    );
                });
            });

            thin_divider(ui, t);

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Ruota Orientamento di 180°").font(font_med(14.0)).color(t.ink));
                    ui.label(RichText::new("Permette di posizionare il cavo di alimentazione a destra o sinistra").size(12.0).color(t.sub));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    changed |= glass_switch(ui, t, &mut self.edit_cfg.board.flip_180);
                });
            });
        });

        if changed {
            self.sync_board();
        }
    }

    fn view_weather(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        self.page_header(
            ui,
            t,
            "Città & Meteo",
            "Configura la località per le condizioni attuali e le previsioni a 5 giorni (Open-Meteo)",
        );

        glass_card(ui, t, |ui| {
            ui.set_width(ui.available_width());
            section_eyebrow(ui, t, "Località Attiva");
            ui.add_space(8.0);

            let summary = if self.snap.preview.weather_summary.is_empty() {
                self.edit_cfg.city.clone()
            } else {
                self.snap.preview.weather_summary.clone()
            };
            ui.label(RichText::new(summary).font(font_semi(22.0)).color(t.accent));
            ui.add_space(14.0);

            // Barra di ricerca stile pillola Liquid Glass (come in Figura 1)
            egui::Frame::none()
                .fill(t.input_fill)
                .stroke(Stroke::new(1.0_f32, t.divider))
                .rounding(Rounding::same(12.0))
                .inner_margin(egui::Margin::symmetric(12.0, 7.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (sr, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        icons::icon_search(ui.painter(), sr, t.muted);
                        let te = ui.add(
                            egui::TextEdit::singleline(&mut self.city_query)
                                .frame(false)
                                .hint_text("Cerca qualsiasi città (es. Acireale, Catania, Roma...)")
                                .desired_width(340.0),
                        );
                        let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if glass_button(ui, t, "Cerca", true).clicked() || enter {
                                if let Some(resp) =
                                    ipc_request(&json!({"op": "search_city", "q": self.city_query}))
                                {
                                    if let Some(arr) = resp.get("results") {
                                        self.city_results =
                                            serde_json::from_value(arr.clone()).unwrap_or_default();
                                    }
                                }
                            }
                        });
                    });
                });

            if !self.city_results.is_empty() {
                ui.add_space(14.0);
                section_eyebrow(ui, t, "Risultati Ricerca");
                ui.add_space(8.0);
                for item in self.city_results.clone() {
                    egui::Frame::none()
                        .fill(t.input_fill)
                        .stroke(Stroke::new(1.0_f32, t.divider))
                        .rounding(Rounding::same(11.0))
                        .inner_margin(egui::Margin::symmetric(14.0, 9.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&item.name).font(font_semi(13.5)).color(t.ink));
                                    ui.label(
                                        RichText::new(format!("{}, {}", item.admin1, item.country))
                                            .size(11.8)
                                            .color(t.sub),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if glass_button(ui, t, "Imposta città", false).clicked() {
                                        self.edit_cfg.city = item.name.clone();
                                        self.city_query = item.name;
                                        self.sync_pc();
                                    }
                                });
                            });
                        });
                    ui.add_space(6.0);
                }
            }
        });
    }

    fn view_shortcuts(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        self.page_header(
            ui,
            t,
            "Shortcuts Rapidi",
            "Personalizza gli 8 pulsanti touch sulla schermata Shortcuts della board",
        );

        glass_card(ui, t, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                section_eyebrow(ui, t, "Griglia 8 Azioni Touch");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if glass_button(ui, t, "Salva Modifiche", true).clicked() {
                        self.sync_pc();
                    }
                });
            });
            ui.add_space(10.0);

            let snap_cfg = self.edit_cfg.clone();
            for (idx, sc) in self.edit_cfg.shortcuts.iter_mut().enumerate() {
                if idx > 0 {
                    thin_divider(ui, t);
                }
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{:02}", idx + 1))
                            .font(font_semi(12.0))
                            .color(t.muted),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut sc.title)
                            .hint_text("Titolo")
                            .desired_width(115.0)
                            .margin(egui::Margin::symmetric(8.0, 5.0)),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut sc.sub)
                            .hint_text("Categoria")
                            .desired_width(72.0)
                            .margin(egui::Margin::symmetric(8.0, 5.0)),
                    );

                    egui::ComboBox::from_id_salt(format!("sc_kind_{}", idx))
                        .width(122.0)
                        .selected_text(match sc.kind.as_str() {
                            "sys" => "Sistema",
                            "app" => "Applicazione",
                            _ => "Sito Chrome",
                        })
                        .show_ui(ui, |ui| {
                            if ui.selectable_value(&mut sc.kind, "url".into(), "Sito Chrome").clicked() {
                                sc.sub = "CHROME".into();
                            }
                            if ui.selectable_value(&mut sc.kind, "sys".into(), "Sistema").clicked() {
                                sc.sub = "SISTEMA".into();
                                if !SYS_ACTIONS.iter().any(|(k, _)| *k == sc.target) {
                                    sc.target = "mute_master".into();
                                }
                            }
                            if ui.selectable_value(&mut sc.kind, "app".into(), "Applicazione").clicked() {
                                sc.sub = "APP".into();
                            }
                        });

                    if sc.kind == "sys" {
                        let cur_lbl = SYS_ACTIONS
                            .iter()
                            .find(|(k, _)| *k == sc.target)
                            .map(|(_, l)| *l)
                            .unwrap_or("Muto / Attivo Audio Master");
                        egui::ComboBox::from_id_salt(format!("sc_sys_{}", idx))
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
                                .hint_text("https://... oppure percorso file")
                                .desired_width(205.0)
                                .margin(egui::Margin::symmetric(8.0, 5.0)),
                        );
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (pr, presp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                        let bg = if presp.hovered() { t.accent } else { t.accent_soft };
                        let fg = if presp.hovered() { Color32::WHITE } else { t.accent };
                        ui.painter().rect_filled(pr, Rounding::same(8.0), bg);
                        icons::icon_play(ui.painter(), pr, fg);
                        if presp.on_hover_text("Prova azione sul PC").clicked() {
                            let _ = ipc_request(&json!({
                                "op": "test_shortcut",
                                "id": sc.id,
                                "cfg": snap_cfg,
                            }));
                        }
                    });
                });
            }
        });
    }

    fn view_system(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        self.page_header(
            ui,
            t,
            "Sistema & Sensori",
            "Gestisci l'esecuzione in background su Windows e i driver opzionali di lettura hardware",
        );

        glass_card(ui, t, |ui| {
            ui.set_width(ui.available_width());
            section_eyebrow(ui, t, "Avvio ed Esecuzione in Background");
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Avvia automaticamente all'accesso di Windows")
                            .font(font_med(14.0))
                            .color(t.ink),
                    );
                    ui.label(
                        RichText::new("Esegue silenziosamente il servizio nella System Tray senza aprire finestre")
                            .size(12.0)
                            .color(t.sub),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if glass_switch(ui, t, &mut self.edit_autostart) {
                        self.sync_pc();
                    }
                });
            });

            thin_divider(ui, t);

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Sincronizza Display Board col Monitor PC (Win+L / StandBy)")
                            .font(font_med(14.0))
                            .color(t.ink),
                    );
                    ui.label(
                        RichText::new(
                            "Attenua o spegne lo schermo 4\" quando blocchi la sessione o il monitor va in pausa",
                        )
                        .size(12.0)
                        .color(t.sub),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if segmented_pills(
                        ui,
                        t,
                        &mut self.edit_cfg.pc_power_sync,
                        &[(0, "Off"), (1, "StandBy"), (2, "Buio 0%")],
                    ) {
                        self.sync_pc();
                    }
                });
            });

            thin_divider(ui, t);

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Temperatura CPU (LibreHardwareMonitor + PawnIO)")
                            .font(font_med(14.0))
                            .color(t.ink),
                    );
                    ui.label(
                        RichText::new(
                            "Disattivato di default: nessun processo o handle driver aperto (compatibile con FACEIT / Vanguard)",
                        )
                        .size(12.0)
                        .color(t.sub),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if glass_switch(ui, t, &mut self.edit_cfg.cpu_temp) {
                        self.sync_board();
                    }
                });
            });
        });

        ui.add_space(16.0);

        glass_card(ui, t, |ui| {
            ui.set_width(ui.available_width());
            section_eyebrow(ui, t, "Diagnostica Servizio");
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Percorso configurazione utente").font(font_med(13.5)).color(t.ink));
                    ui.label(
                        RichText::new(crate::config::config_file_path().display().to_string())
                            .size(12.0)
                            .color(t.sub),
                    );
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let font = font_med(12.5);
                    let fg = Color32::WHITE;
                    let galley = ui
                        .painter()
                        .layout_no_wrap("Arresta Servizio Background".to_owned(), font, fg);
                    let (r, resp) =
                        ui.allocate_exact_size(Vec2::new(galley.size().x + 24.0, 32.0), Sense::click());
                    ui.painter().rect_filled(r, Rounding::same(9.5), t.danger);
                    ui.painter().galley(
                        Pos2::new(
                            r.center().x - galley.size().x * 0.5,
                            r.center().y - galley.size().y * 0.5,
                        ),
                        galley,
                        fg,
                    );
                    if resp.clicked() {
                        let _ = ipc_request(&json!({"op": "quit"}));
                        std::process::exit(0);
                    }
                });
            });
        });
    }
}

impl eframe::App for DesktopPanelApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_poll.elapsed() >= Duration::from_millis(850) {
            self.last_poll = Instant::now();
            self.poll_daemon(false);
        }
        ctx.request_repaint_after(Duration::from_millis(850));

        let theme = if self.dark_ui {
            GlassTheme::dark()
        } else {
            GlassTheme::light()
        };
        apply_base_visuals(ctx, &theme);
        paint_liquid_backdrop(ctx, &theme);

        self.render_sidebar(ctx, &theme);

        egui::CentralPanel::default()
            .frame(egui::Frame::none().inner_margin(egui::Margin::symmetric(28.0, 24.0)))
            .show(ctx, |ui| {
                let content_w = ui.available_width();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(content_w);
                        ui.set_max_width(content_w);
                        match self.page {
                            NavPage::Overview => self.view_overview(ui, &theme),
                            NavPage::Display => self.view_display(ui, &theme),
                            NavPage::Weather => self.view_weather(ui, &theme),
                            NavPage::Shortcuts => self.view_shortcuts(ui, &theme),
                            NavPage::System => self.view_system(ui, &theme),
                        }
                    });
            });

        // Supporto esportazione screenshot ad alta definizione (--dump-ui <percorso.png>)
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

pub fn run_settings_window(dump_path: Option<PathBuf>) {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Desk Panel — Impostazioni")
            .with_inner_size([960.0, 640.0])
            .with_min_inner_size([840.0, 540.0]),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "Desk Panel — Impostazioni",
        options,
        Box::new(move |cc| {
            install_inter_fonts(&cc.egui_ctx);
            Ok(Box::new(DesktopPanelApp::new(dump_path)))
        }),
    );
}
