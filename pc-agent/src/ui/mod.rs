pub mod icons;
pub mod theme;

use crate::config::{AgentConfig, DaemonSnapshot, DiscoveredBoard};
use crate::discovery_logic::{link_kind, link_label};
use crate::daemon::ipc_request;
use crate::weather::CitySearchResult;

use eframe::egui::{self, Align, Color32, Layout, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2};
use serde_json::json;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use theme::{
    apply_base_visuals, draw_specular_rim, font_med, font_semi, glass_button, glass_card,
    glass_slider_i32, glass_switch, install_inter_fonts, paint_liquid_backdrop, section_eyebrow,
    segmented_pills, setting_row, thin_divider, GlassTheme,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavSection {
    Network = 0,
    Style = 1,
    Display = 2,
    Weather = 3,
    Actions = 4,
    System = 5,
}

impl NavSection {
    fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::Style,
            2 => Self::Display,
            3 => Self::Weather,
            4 => Self::Actions,
            5 => Self::System,
            _ => Self::Network,
        }
    }
}

const ACCENT_PALETTES: [(&str, Color32); 6] = [
    ("Ghiaccio", Color32::from_rgb(0x0A, 0x6C, 0xF0)),
    ("Salvia", Color32::from_rgb(0x13, 0x8A, 0x63)),
    ("Ambra", Color32::from_rgb(0xD4, 0x6B, 0x08)),
    ("Lavanda", Color32::from_rgb(0x63, 0x4E, 0xE8)),
    ("Grafite", Color32::from_rgb(0x47, 0x55, 0x69)),
    ("Borgogna", Color32::from_rgb(0x9E, 0x1F, 0x47)),
];

const SYS_ACTIONS: [(&str, &str); 6] = [
    ("mute_master", "Muto / Attivo Audio Master"),
    ("mic_mute", "Muto / Attivo Microfono"),
    ("play_pause", "Play / Pausa Multimedia"),
    ("next_track", "Traccia Successiva"),
    ("screenclip", "Cattura Schermo (Win+Shift+S)"),
    ("lock_pc", "Blocca Sessione Windows"),
];

pub struct DesktopPanelApp {
    section: NavSection,
    dark_ui: bool,
    snap: DaemonSnapshot,
    edit_cfg: AgentConfig,
    edit_autostart: bool,
    selected_sc: usize,
    city_query: String,
    city_results: Vec<CitySearchResult>,
    cpu_hist: VecDeque<f32>,
    gpu_hist: VecDeque<f32>,
    toast: Option<(String, Instant)>,
    last_poll: Instant,
    dump_path: Option<PathBuf>,
    dump_frames: u32,
    dump_requested: bool,
}

impl DesktopPanelApp {
    pub fn new(dump_path: Option<PathBuf>, start_dark: bool, start_page: Option<usize>) -> Self {
        let mut cpu_hist = VecDeque::with_capacity(28);
        let mut gpu_hist = VecDeque::with_capacity(28);
        for i in 0..20 {
            let s = (i as f32 * 0.45).sin();
            cpu_hist.push_back(18.0 + s * 6.0);
            gpu_hist.push_back(12.0 + (i as f32 * 0.35).cos() * 5.0);
        }

        let mut app = Self {
            section: start_page.map(NavSection::from_index).unwrap_or(NavSection::Network),
            dark_ui: start_dark,
            snap: DaemonSnapshot::default(),
            edit_cfg: AgentConfig::default(),
            edit_autostart: false,
            selected_sc: 0,
            city_query: String::new(),
            city_results: Vec::new(),
            cpu_hist,
            gpu_hist,
            toast: None,
            last_poll: Instant::now() - Duration::from_secs(5),
            dump_path,
            dump_frames: 0,
            dump_requested: false,
        };
        app.poll_daemon(true);
        app
    }

    fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn poll_daemon(&mut self, overwrite_form: bool) {
        if let Some(resp) = ipc_request(&json!({"op": "get_snapshot"})) {
            if let Some(sv) = resp.get("snapshot") {
                if let Ok(snap) = serde_json::from_value::<DaemonSnapshot>(sv.clone()) {
                    if self.cpu_hist.len() >= 28 {
                        self.cpu_hist.pop_front();
                    }
                    self.cpu_hist.push_back(snap.preview.cpu_load);

                    if self.gpu_hist.len() >= 28 {
                        self.gpu_hist.pop_front();
                    }
                    self.gpu_hist.push_back(snap.preview.gpu_load.unwrap_or(0) as f32);

                    if overwrite_form {
                        self.edit_cfg = snap.cfg.clone();
                        self.edit_autostart = snap.autostart;
                        self.city_query = snap.cfg.city.clone();
                    } else {
                        self.edit_cfg.board = snap.cfg.board.clone();
                        self.edit_cfg.cpu_temp = snap.cfg.cpu_temp;
                        // Con la ricerca automatica la destinazione la decide l'agent: mostrare quella vera
                        if snap.cfg.auto_discover {
                            self.edit_cfg.board_target = snap.cfg.board_target.clone();
                        }
                    }
                    self.snap = snap;
                }
            }
        }
    }

    fn sync_board(&mut self) {
        let _ = ipc_request(&json!({
            "op": "push_board_cfg",
            "board": self.edit_cfg.board,
            "cpu_temp": self.edit_cfg.cpu_temp,
        }));
        self.notify("Sincronizzato con la Board");
    }

    fn sync_pc(&mut self) {
        let _ = ipc_request(&json!({
            "op": "update_pc_cfg",
            "cfg": self.edit_cfg,
            "autostart": self.edit_autostart,
        }));
        self.notify("Impostazioni salvate");
        self.poll_daemon(false);
    }

    /// Barra laterale flottante a icone in vetro liquido (ispirata al dock verticale Liquid Glass)
    fn render_icon_rail(&mut self, ctx: &egui::Context, t: &GlassTheme) {
        egui::SidePanel::left("liquid_icon_rail")
            .resizable(false)
            .show_separator_line(false)
            .exact_width(106.0)
            .frame(egui::Frame::none().inner_margin(egui::Margin {
                left: 16.0,
                right: 4.0,
                top: 16.0,
                bottom: 16.0,
            }))
            .show(ctx, |ui| {
                let rail_h = ui.available_height();
                let rail_w = ui.available_width();
                let (rail_rect, _) = ui.allocate_exact_size(Vec2::new(rail_w, rail_h), Sense::hover());

                // 1. Ombra morbida + corpo capsula flottante (r = 26) + riflesso speculare superiore
                let shadow_shape = t.ambient_shadow.as_shape(rail_rect, Rounding::same(26.0));
                ui.painter().add(shadow_shape);
                ui.painter().rect(
                    rail_rect,
                    Rounding::same(26.0),
                    t.rail_fill,
                    Stroke::new(1.0_f32, t.edge_border),
                );
                draw_specular_rim(ui.painter(), rail_rect, 26.0, t);

                // 2. Marchio superiore dentro squircle concentrico
                let brand_sq = Rect::from_center_size(
                    Pos2::new(rail_rect.center().x, rail_rect.top() + 34.0),
                    Vec2::splat(40.0),
                );
                ui.painter().rect(
                    brand_sq,
                    Rounding::same(13.0),
                    t.rail_active,
                    Stroke::new(1.0_f32, t.edge_border),
                );
                icons::draw_brand_mark(
                    ui.painter(),
                    brand_sq,
                    t.accent,
                    Color32::from_rgb(0x38, 0x98, 0xFF),
                );

                // 3. 6 Pulsanti a Icona Vettoriale + micro-etichetta minimale
                let items: [(NavSection, &str); 6] = [
                    (NavSection::Network, "Rete"),
                    (NavSection::Style, "Stile"),
                    (NavSection::Display, "Display"),
                    (NavSection::Weather, "Meteo"),
                    (NavSection::Actions, "Azioni"),
                    (NavSection::System, "Sistema"),
                ];

                let mut y = rail_rect.top() + 76.0;
                for (sec, label) in items {
                    let active = self.section == sec;
                    let item_rect = Rect::from_center_size(
                        Pos2::new(rail_rect.center().x, y + 29.0),
                        Vec2::new(66.0, 56.0),
                    );
                    let resp = ui.interact(item_rect, ui.make_persistent_id(("rail_nav", label)), Sense::click());
                    if resp.clicked() {
                        self.section = sec;
                    }

                    let p = ui.painter();
                    if active {
                        p.rect_filled(
                            item_rect.translate(Vec2::new(0.0, 2.5)),
                            Rounding::same(16.0),
                            Color32::from_rgba_unmultiplied(14, 44, 88, if t.dark { 75 } else { 18 }),
                        );
                        p.rect(
                            item_rect,
                            Rounding::same(16.0),
                            t.rail_active,
                            Stroke::new(1.0_f32, t.edge_border),
                        );
                    } else if resp.hovered() {
                        p.rect_filled(
                            item_rect,
                            Rounding::same(16.0),
                            Color32::from_rgba_unmultiplied(255, 255, 255, if t.dark { 18 } else { 115 }),
                        );
                    }

                    let ic_col = if active { t.accent } else { t.sub };
                    let ic_rect = Rect::from_center_size(
                        Pos2::new(item_rect.center().x, item_rect.top() + 19.0),
                        Vec2::splat(21.0),
                    );
                    match sec {
                        NavSection::Network => icons::icon_grid(p, ic_rect, ic_col),
                        NavSection::Style => icons::icon_palette(p, ic_rect, ic_col),
                        NavSection::Display => icons::icon_display(p, ic_rect, ic_col),
                        NavSection::Weather => icons::icon_weather(p, ic_rect, ic_col),
                        NavSection::Actions => icons::icon_bolt(p, ic_rect, ic_col),
                        NavSection::System => icons::icon_chip(p, ic_rect, ic_col),
                    }

                    let lbl_font = if active { font_semi(10.5) } else { font_med(10.5) };
                    let lbl_col = if active { t.ink } else { t.muted };
                    let galley = p.layout_no_wrap(label.to_owned(), lbl_font, lbl_col);
                    p.galley(
                        Pos2::new(
                            item_rect.center().x - galley.size().x * 0.5,
                            item_rect.bottom() - 16.5,
                        ),
                        galley,
                        lbl_col,
                    );

                    y += 62.0;
                }

                // 4. Indicatore luminoso di connessione in fondo alla barra flottante
                let foot_center = Pos2::new(rail_rect.center().x, rail_rect.bottom() - 28.0);
                let foot_rect = Rect::from_center_size(foot_center, Vec2::new(56.0, 34.0));
                let f_resp = ui.interact(foot_rect, ui.make_persistent_id("rail_conn_badge"), Sense::hover());

                let (dot_col, tip_txt) = if self.snap.connected {
                    (t.ok, format!("Board connessa · {}", self.snap.active_target))
                } else {
                    (t.warm, format!("In attesa della board · {}", self.snap.active_target))
                };
                ui.painter()
                    .rect_filled(foot_rect, Rounding::same(13.0), t.surface_tint);
                let [r, g, b, _] = dot_col.to_srgba_unmultiplied();
                ui.painter().circle_filled(
                    Pos2::new(foot_center.x - 12.0, foot_center.y),
                    7.5,
                    Color32::from_rgba_unmultiplied(r, g, b, 38),
                );
                ui.painter()
                    .circle_filled(Pos2::new(foot_center.x - 12.0, foot_center.y), 4.2, dot_col);
                let st_lbl = if self.snap.connected { "ON" } else { "..." };
                let g_st = ui.painter().layout_no_wrap(st_lbl.to_owned(), font_semi(10.5), t.ink);
                ui.painter().galley(
                    Pos2::new(foot_center.x - 1.0, foot_center.y - g_st.size().y * 0.5),
                    g_st,
                    t.ink,
                );
                f_resp.on_hover_text(tip_txt);
            });
    }

    fn page_header(&mut self, ui: &mut egui::Ui, t: &GlassTheme, title: &str, subtitle: &str) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(RichText::new(title).font(font_semi(22.0)).color(t.ink));
                ui.label(RichText::new(subtitle).size(13.0).color(t.sub));
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut ui_mode = if self.dark_ui { 1 } else { 0 };
                if segmented_pills(ui, t, &mut ui_mode, &[(0, "Chiaro"), (1, "Scuro")]) {
                    self.dark_ui = ui_mode == 1;
                }
                if let Some((ref msg, ts)) = self.toast {
                    if ts.elapsed() < Duration::from_millis(2400) {
                        ui.add_space(10.0);
                        let g = ui.painter().layout_no_wrap(msg.clone(), font_med(12.0), t.ok);
                        let (tr, _) =
                            ui.allocate_exact_size(Vec2::new(g.size().x + 24.0, 30.0), Sense::hover());
                        ui.painter().rect_filled(
                            tr,
                            Rounding::same(11.0),
                            Color32::from_rgba_unmultiplied(16, 146, 86, 28),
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
        ui.add_space(20.0);
    }

    // ==================== SEZIONE 0: RETE & PANORAMICA ====================
    fn view_network(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        self.page_header(
            ui,
            t,
            "Stato & Rete",
            "Telemetria in tempo reale e collegamento automatico Powerline / Wi-Fi",
        );

        let pv = self.snap.preview.clone();
        ui.columns(3, |cols| {
            glass_card(&mut cols[0], t, |ui| {
                section_eyebrow(ui, t, "Processore");
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(
                            RichText::new(format!("{:.0}%", pv.cpu_load))
                                .font(font_semi(25.0))
                                .color(t.ink),
                        );
                        let ct = pv
                            .cpu_temp
                            .map(|c| format!("{:.0}°C · PawnIO", c))
                            .unwrap_or_else(|| format!("RAM {:.1} GB", pv.ram_used_gb));
                        ui.label(RichText::new(ct).size(12.2).color(t.sub));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (sr, _) = ui.allocate_exact_size(Vec2::new(72.0, 32.0), Sense::hover());
                        let vals: Vec<f32> = self.cpu_hist.iter().copied().collect();
                        icons::draw_sparkline(ui.painter(), sr, &vals, t.accent);
                    });
                });
            });

            glass_card(&mut cols[1], t, |ui| {
                section_eyebrow(ui, t, "Scheda Video");
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        let gl = pv.gpu_load.unwrap_or(0);
                        ui.label(
                            RichText::new(format!("{}%", gl))
                                .font(font_semi(25.0))
                                .color(t.ink),
                        );
                        let gt = pv
                            .gpu_temp
                            .map(|c| format!("{}°C · Attiva", c))
                            .unwrap_or_else(|| "NVIDIA NVML".into());
                        ui.label(RichText::new(gt).size(12.2).color(t.ok));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (sr, _) = ui.allocate_exact_size(Vec2::new(72.0, 32.0), Sense::hover());
                        let vals: Vec<f32> = self.gpu_hist.iter().copied().collect();
                        icons::draw_sparkline(ui.painter(), sr, &vals, t.ok);
                    });
                });
            });

            glass_card(&mut cols[2], t, |ui| {
                section_eyebrow(ui, t, "Rete & Meteo");
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let ping_txt = pv
                        .ping_ms
                        .map(|ms| format!("{} ms", ms))
                        .unwrap_or_else(|| "— ms".into());
                    ui.label(RichText::new(ping_txt).font(font_semi(25.0)).color(t.ink));
                    let wx_txt = if pv.weather_summary.is_empty() {
                        self.edit_cfg.city.clone()
                    } else {
                        pv.weather_summary.clone()
                    };
                    ui.label(RichText::new(wx_txt).size(12.2).color(t.sub));
                });
            });
        });

        ui.add_space(18.0);

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, "Collegamento STM32MP157F-DK2");
            ui.add_space(12.0);

            let mut auto_disc = self.edit_cfg.auto_discover;
            let mut toggled = false;
            setting_row(
                ui,
                t,
                "Ricerca automatica sulla rete locale",
                "Rileva l'IP della board in Wi-Fi 2.4 GHz tramite broadcast UDP sulla porta 7777",
                |ui| {
                    if glass_switch(ui, t, &mut auto_disc) {
                        toggled = true;
                    }
                },
            );
            if toggled {
                self.edit_cfg.auto_discover = auto_disc;
                self.sync_pc();
            }

            thin_divider(ui, t);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Destinazione:").font(font_med(13.5)).color(t.ink));
                ui.add_space(8.0);
                if self.edit_cfg.auto_discover {
                    // Valore reale: la board collegata adesso, altrimenti l'ultima trovata
                    let mut shown = if self.snap.connected {
                        self.snap.active_target.clone()
                    } else {
                        self.snap.cfg.board_target.clone()
                    };
                    ui.add_enabled(
                        false,
                        egui::TextEdit::singleline(&mut shown)
                            .desired_width(180.0)
                            .margin(egui::Margin::symmetric(10.0, 6.0)),
                    );
                } else {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.edit_cfg.board_target)
                            .desired_width(180.0)
                            .margin(egui::Margin::symmetric(10.0, 6.0)),
                    );
                }
                if !self.edit_cfg.auto_discover && glass_button(ui, t, "Connetti", false).clicked() {
                    self.sync_pc();
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if glass_button(ui, t, "Scansiona Rete", true).clicked() {
                        if let Some(resp) = ipc_request(&json!({"op": "discover_now"})) {
                            if let Some(arr) = resp.get("boards") {
                                if let Ok(found) =
                                    serde_json::from_value::<Vec<DiscoveredBoard>>(arr.clone())
                                {
                                    let n = found.len();
                                    self.snap.discovered = found;
                                    self.notify(if n > 0 {
                                        format!("Rilevati {} dispositivi sulla rete", n)
                                    } else {
                                        "Nessuna board rilevata al momento".into()
                                    });
                                }
                            }
                        }
                    }
                });
            });

            if !self.snap.discovered.is_empty() {
                ui.add_space(14.0);
                for b in self.snap.discovered.clone() {
                    egui::Frame::none()
                        .fill(t.surface_tint)
                        .stroke(Stroke::new(1.0_f32, t.divider))
                        .rounding(Rounding::same(12.0))
                        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (ir, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                                icons::icon_wifi(ui.painter(), ir, t.accent);
                                // Strada attiva (se collegata) e strade di riserva della stessa board
                                let paths = b.all_addrs();
                                let active_addr = paths
                                    .iter()
                                    .find(|a| self.snap.connected && **a == self.snap.active_target)
                                    .cloned()
                                    .unwrap_or_else(|| b.addr());
                                let active_ip = active_addr.rsplit_once(':').map(|x| x.0).unwrap_or("");
                                let kind = link_label(link_kind(active_ip));
                                ui.label(
                                    RichText::new(format!("{}  ·  {}", b.host, active_addr))
                                        .font(font_semi(13.2))
                                        .color(t.ink),
                                );
                                ui.label(RichText::new(kind).size(12.0).color(t.muted));
                                let spare: Vec<String> = paths
                                    .iter()
                                    .filter(|a| **a != active_addr)
                                    .map(|a| {
                                        let ip = a.rsplit_once(':').map(|x| x.0).unwrap_or("");
                                        format!("{} {}", link_label(link_kind(ip)), a)
                                    })
                                    .collect();
                                if !spare.is_empty() {
                                    ui.label(
                                        RichText::new(format!("riserva: {}", spare.join(", ")))
                                            .size(11.5)
                                            .color(t.muted),
                                    );
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let is_cur = self.snap.active_target == active_addr && self.snap.connected;
                                    let lbl = if is_cur { "Connesso" } else { "Seleziona" };
                                    if glass_button(ui, t, lbl, false).clicked() {
                                        self.edit_cfg.board_target = active_addr;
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

    // ==================== SEZIONE 1: STILE & PALETTE ====================
    fn view_style(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        self.page_header(
            ui,
            t,
            "Stile & Palette",
            "Personalizza il materiale visivo, la lingua e l'accento cromatico della dashboard",
        );

        let mut changed = false;

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, "Estetica Dashboard 800×480");
            ui.add_space(14.0);

            setting_row(
                ui,
                t,
                "Tema della Dashboard",
                "Scegli tra vetro ghiaccio chiaro oppure ossidiana scura ad alto contrasto",
                |ui| {
                    changed |= segmented_pills(
                        ui,
                        t,
                        &mut self.edit_cfg.board.theme,
                        &[(0, "Chiaro"), (1, "Scuro")],
                    );
                },
            );

            thin_divider(ui, t);

            setting_row(
                ui,
                t,
                "Lingua Interfaccia",
                "Formatta data estesa, condizioni meteo ed etichette sullo schermo 4 pollici",
                |ui| {
                    changed |= segmented_pills(
                        ui,
                        t,
                        &mut self.edit_cfg.board.lang,
                        &[(0, "Italiano"), (1, "English")],
                    );
                },
            );

            thin_divider(ui, t);

            let cur_name = ACCENT_PALETTES
                .get(self.edit_cfg.board.accent.clamp(0, 5) as usize)
                .map(|p| p.0)
                .unwrap_or("Ghiaccio");
            let desc = format!("Tinta attiva sugli indicatori e sui gauge: {}", cur_name);
            setting_row(ui, t, "Colore Accento", &desc, |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for (idx, (name, col)) in ACCENT_PALETTES.iter().enumerate().rev() {
                    let sel = self.edit_cfg.board.accent == idx as i32;
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                    if resp.clicked() {
                        self.edit_cfg.board.accent = idx as i32;
                        changed = true;
                    }
                    let p = ui.painter();
                    let rad = if sel {
                        12.0
                    } else if resp.hovered() {
                        13.0
                    } else {
                        11.5
                    };
                    if sel {
                        p.circle_stroke(r.center(), 16.0, Stroke::new(2.0_f32, *col));
                    }
                    p.circle_filled(
                        r.center() + Vec2::new(0.0, 2.0),
                        rad,
                        Color32::from_rgba_unmultiplied(0, 15, 40, 35),
                    );
                    p.circle_filled(r.center(), rad, *col);
                    // Punto di rifrazione speculare sulla sfera di vetro
                    p.circle_filled(
                        r.center() - Vec2::new(rad * 0.34, rad * 0.34),
                        rad * 0.28,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 135),
                    );
                    resp.on_hover_text(*name);
                }
            });
        });

        if changed {
            self.sync_board();
        }
    }

    // ==================== SEZIONE 2: DISPLAY & RISPARMIO ====================
    fn view_display(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        self.page_header(
            ui,
            t,
            "Display & StandBy",
            "Controlla la retroilluminazione hardware MIPI-DSI, l'orientamento e la pausa automatica",
        );

        let mut board_changed = false;
        let mut pc_changed = false;

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, "Pannello Touch 4\" · STM32MP157F-DK2");
            ui.add_space(14.0);

            let br_desc = format!(
                "Intensità attuale del pannello: {}%",
                self.edit_cfg.board.brightness
            );
            setting_row(ui, t, "Luminosità Schermo", &br_desc, |ui| {
                board_changed |=
                    glass_slider_i32(ui, t, &mut self.edit_cfg.board.brightness, 20..=100, 250.0);
            });

            thin_divider(ui, t);

            setting_row(
                ui,
                t,
                "Orologio StandBy su Inattività",
                "Mostra l'orologio notturno attenuato dopo un periodo senza tocchi o a PC spento",
                |ui| {
                    board_changed |= segmented_pills(
                        ui,
                        t,
                        &mut self.edit_cfg.board.auto_ambient,
                        &[(0, "Mai"), (1, "5 min"), (2, "15 min"), (3, "No PC")],
                    );
                },
            );

            thin_divider(ui, t);

            setting_row(
                ui,
                t,
                "Sincronizza col Monitor di Windows (Win+L)",
                "Attenua o spegne automaticamente il display quando blocchi o sospendi il PC",
                |ui| {
                    pc_changed |= segmented_pills(
                        ui,
                        t,
                        &mut self.edit_cfg.pc_power_sync,
                        &[(0, "Off"), (1, "StandBy"), (2, "Buio 0%")],
                    );
                },
            );

            thin_divider(ui, t);

            setting_row(
                ui,
                t,
                "Ruota Orientamento di 180°",
                "Inverte il quadro orizzontale per far uscire il cavo USB-C a destra oppure a sinistra",
                |ui| {
                    board_changed |= glass_switch(ui, t, &mut self.edit_cfg.board.flip_180);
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

    // ==================== SEZIONE 3: METEO ====================
    fn view_weather(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        self.page_header(
            ui,
            t,
            "Città & Meteo",
            "Imposta la località per temperatura attuale e previsioni a 5 giorni (Open-Meteo)",
        );

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, "Località Attiva");
            ui.add_space(8.0);

            let summary = if self.snap.preview.weather_summary.is_empty() {
                self.edit_cfg.city.clone()
            } else {
                self.snap.preview.weather_summary.clone()
            };
            ui.label(RichText::new(summary).font(font_semi(24.0)).color(t.accent));
            ui.add_space(16.0);

            egui::Frame::none()
                .fill(t.surface_tint)
                .stroke(Stroke::new(1.0_f32, t.edge_border))
                .rounding(Rounding::same(13.0))
                .inner_margin(egui::Margin::symmetric(14.0, 8.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (sr, _) = ui.allocate_exact_size(Vec2::splat(17.0), Sense::hover());
                        icons::icon_search(ui.painter(), sr, t.muted);
                        let te = ui.add(
                            egui::TextEdit::singleline(&mut self.city_query)
                                .frame(false)
                                .hint_text("Cerca qualsiasi città (es. Catania, Acireale, Milano...)")
                                .desired_width(380.0),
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
                ui.add_space(16.0);
                section_eyebrow(ui, t, "Risultati");
                ui.add_space(8.0);
                for item in self.city_results.iter().take(4).cloned().collect::<Vec<_>>() {
                    egui::Frame::none()
                        .fill(t.surface_tint)
                        .stroke(Stroke::new(1.0_f32, t.divider))
                        .rounding(Rounding::same(12.0))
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
                                    if glass_button(ui, t, "Imposta", false).clicked() {
                                        // Nome, regione, paese e coordinate: niente omonimi
                                        self.edit_cfg.set_city_from(&item);
                                        self.city_query = item.name.clone();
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

    // ==================== SEZIONE 4: AZIONI TOUCH (GRIGLIA VISUALE 4x2) ====================
    fn view_actions(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        self.page_header(
            ui,
            t,
            "Azioni Rapide Touch",
            "Seleziona un tasto della griglia 4×2 per personalizzarne funzione e collegamento",
        );

        // 1. Griglia visuale 4x2 identica alla disposizione fisica sulla STM32MP157
        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, "Mappa Tasti sulla Board (Tocca per modificare)");
            ui.add_space(12.0);

            for row in 0..2 {
                ui.columns(4, |cols| {
                    for col in 0..4 {
                        let idx = row * 4 + col;
                        let sel = self.selected_sc == idx;
                        let (title, sub) = self
                            .edit_cfg
                            .shortcuts
                            .get(idx)
                            .map(|s| (s.title.clone(), s.sub.clone()))
                            .unwrap_or_default();

                        let w = cols[col].available_width();
                        let (rect, resp) =
                            cols[col].allocate_exact_size(Vec2::new(w, 72.0), Sense::click());
                        if resp.clicked() {
                            self.selected_sc = idx;
                        }

                        let fill = if sel {
                            if t.dark {
                                t.rail_active
                            } else {
                                Color32::from_rgba_unmultiplied(10, 108, 240, 18)
                            }
                        } else if resp.hovered() {
                            if t.dark {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 22)
                            } else {
                                Color32::from_rgba_unmultiplied(220, 235, 252, 185)
                            }
                        } else if t.dark {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 11)
                        } else {
                            Color32::from_rgba_unmultiplied(232, 242, 252, 175)
                        };
                        let border = if sel {
                            Stroke::new(1.8_f32, t.accent)
                        } else {
                            Stroke::new(1.0_f32, t.divider)
                        };

                        let p = cols[col].painter();
                        p.rect(rect, Rounding::same(14.0), fill, border);

                        let g_sub = p.layout_no_wrap(
                            format!("{:02} · {}", idx + 1, sub.to_uppercase()),
                            font_semi(10.0),
                            if sel { t.accent } else { t.muted },
                        );
                        p.galley(Pos2::new(rect.left() + 14.0, rect.top() + 14.0), g_sub, t.accent);

                        let g_tit = p.layout_no_wrap(title, font_semi(13.8), t.ink);
                        p.galley(Pos2::new(rect.left() + 14.0, rect.top() + 36.0), g_tit, t.ink);
                    }
                });
                if row == 0 {
                    ui.add_space(10.0);
                }
            }
        });

        ui.add_space(16.0);

        // 2. Inspector pulito per il singolo tasto selezionato
        let sel_idx = self.selected_sc.min(self.edit_cfg.shortcuts.len().saturating_sub(1));
        let snap_cfg = self.edit_cfg.clone();
        let mut do_save = false;
        let mut test_id: Option<String> = None;

        if let Some(sc) = self.edit_cfg.shortcuts.get_mut(sel_idx) {
            glass_card(ui, t, |ui| {
                ui.horizontal(|ui| {
                    section_eyebrow(ui, t, &format!("Modifica Tasto {:02}", sel_idx + 1));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if glass_button(ui, t, "Salva Tasto", true).clicked() {
                            do_save = true;
                        }
                        ui.add_space(6.0);
                        if glass_button(ui, t, "Prova sul PC", false).clicked() {
                            test_id = Some(sc.id.clone());
                        }
                    });
                });

                ui.add_space(12.0);

                let mut kind_idx = match sc.kind.as_str() {
                    "sys" => 1,
                    "app" => 2,
                    _ => 0,
                };
                setting_row(
                    ui,
                    t,
                    "Tipo di Azione",
                    "Scegli se aprire una pagina web in Chrome, un comando di sistema o un'app",
                    |ui| {
                        if segmented_pills(
                            ui,
                            t,
                            &mut kind_idx,
                            &[(0, "Sito Web"), (1, "Sistema"), (2, "App")],
                        ) {
                            match kind_idx {
                                1 => {
                                    sc.kind = "sys".into();
                                    sc.sub = "SISTEMA".into();
                                    if !SYS_ACTIONS.iter().any(|(k, _)| *k == sc.target) {
                                        sc.target = "mute_master".into();
                                    }
                                }
                                2 => {
                                    sc.kind = "app".into();
                                    sc.sub = "APP".into();
                                }
                                _ => {
                                    sc.kind = "url".into();
                                    sc.sub = "CHROME".into();
                                }
                            }
                        }
                    },
                );

                thin_divider(ui, t);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Etichetta:").font(font_med(13.5)).color(t.ink));
                    ui.add(
                        egui::TextEdit::singleline(&mut sc.title)
                            .desired_width(150.0)
                            .margin(egui::Margin::symmetric(10.0, 6.0)),
                    );
                    ui.add_space(12.0);
                    ui.label(RichText::new("Destinazione:").font(font_med(13.5)).color(t.ink));
                    if sc.kind == "sys" {
                        let cur_lbl = SYS_ACTIONS
                            .iter()
                            .find(|(k, _)| *k == sc.target)
                            .map(|(_, l)| *l)
                            .unwrap_or("Muto / Attivo Audio Master");
                        egui::ComboBox::from_id_salt("sc_inspector_sys")
                            .width(260.0)
                            .selected_text(cur_lbl)
                            .show_ui(ui, |ui| {
                                for (k, lbl) in SYS_ACTIONS {
                                    ui.selectable_value(&mut sc.target, k.into(), lbl);
                                }
                            });
                    } else {
                        ui.add(
                            egui::TextEdit::singleline(&mut sc.target)
                                .hint_text("https://... oppure percorso eseguibile")
                                .desired_width(290.0)
                                .margin(egui::Margin::symmetric(10.0, 6.0)),
                        );
                    }
                });
            });
        }

        if let Some(id) = test_id {
            let _ = ipc_request(&json!({
                "op": "test_shortcut",
                "id": id,
                "cfg": snap_cfg,
            }));
        }
        if do_save {
            self.sync_pc();
        }
    }

    // ==================== SEZIONE 5: SISTEMA, SENSORI & SICUREZZA ====================
    fn view_system(&mut self, ui: &mut egui::Ui, t: &GlassTheme) {
        self.page_header(
            ui,
            t,
            "Sistema & Sensori",
            "Campionamento telemetria, driver opzionali, avvio automatico e sicurezza LAN",
        );

        let mut board_changed = false;
        let mut pc_changed = false;

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, "Sensori Hardware");
            ui.add_space(12.0);

            setting_row(
                ui,
                t,
                "Frequenza di Campionamento",
                "Intervallo di aggiornamento dei dati inviati dal PC alla STM32MP157",
                |ui| {
                    board_changed |= segmented_pills(
                        ui,
                        t,
                        &mut self.edit_cfg.board.interval_idx,
                        &[(0, "0.5 s"), (1, "1.0 s"), (2, "2.0 s")],
                    );
                },
            );

            thin_divider(ui, t);

            setting_row(
                ui,
                t,
                "Soglia Allerta Temperatura",
                "Colora in ambra gli archi CPU e GPU al superamento della temperatura scelta",
                |ui| {
                    board_changed |= segmented_pills(
                        ui,
                        t,
                        &mut self.edit_cfg.board.warn_temp_c,
                        &[(75, "75°C"), (80, "80°C"), (85, "85°C")],
                    );
                },
            );

            thin_divider(ui, t);

            setting_row(
                ui,
                t,
                "Temperatura CPU (LibreHardwareMonitor + PawnIO)",
                "Disattivato di default per compatibilità totale con anti-cheat (FACEIT / Vanguard)",
                |ui| {
                    board_changed |= glass_switch(ui, t, &mut self.edit_cfg.cpu_temp);
                },
            );
        });

        ui.add_space(16.0);

        glass_card(ui, t, |ui| {
            section_eyebrow(ui, t, "Servizio Windows & Sicurezza");
            ui.add_space(12.0);

            setting_row(
                ui,
                t,
                "Avvia automaticamente all'accesso di Windows",
                "Esegue il servizio silenziosamente nella System Tray a zero impatto GPU",
                |ui| {
                    pc_changed |= glass_switch(ui, t, &mut self.edit_autostart);
                },
            );

            thin_divider(ui, t);

            let mut gen_tok = false;
            let mut apply_tok = false;
            setting_row(
                ui,
                t,
                "Codice di Sicurezza LAN (Opzionale)",
                "Protegge comandi su Wi-Fi condivise · lascia vuoto sulla rete di casa",
                |ui| {
                    if glass_button(ui, t, "Applica", false).clicked() {
                        apply_tok = true;
                    }
                    if glass_button(ui, t, "Genera", false).clicked() {
                        gen_tok = true;
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut self.edit_cfg.lan_token)
                            .hint_text("Libero")
                            .desired_width(105.0)
                            .margin(egui::Margin::symmetric(10.0, 6.0)),
                    );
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

            thin_divider(ui, t);

            let cfg_path = crate::config::config_file_path().display().to_string();
            setting_row(ui, t, "Servizio in Background", &cfg_path, |ui| {
                let font = font_med(12.4);
                let fg = Color32::WHITE;
                let galley = ui
                    .painter()
                    .layout_no_wrap("Arresta Servizio".to_owned(), font, fg);
                let (r, resp) =
                    ui.allocate_exact_size(Vec2::new(galley.size().x + 26.0, 32.0), Sense::click());
                ui.painter().rect_filled(r, Rounding::same(10.5), t.danger);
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

        self.render_icon_rail(ctx, &theme);

        egui::CentralPanel::default()
            .frame(egui::Frame::none().inner_margin(egui::Margin {
                left: 18.0,
                right: 28.0,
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
                            NavSection::Network => self.view_network(ui, &theme),
                            NavSection::Style => self.view_style(ui, &theme),
                            NavSection::Display => self.view_display(ui, &theme),
                            NavSection::Weather => self.view_weather(ui, &theme),
                            NavSection::Actions => self.view_actions(ui, &theme),
                            NavSection::System => self.view_system(ui, &theme),
                        }
                    });
            });

        // Esportazione screenshot (--dump-ui <percorso.png> [--dark] [--page N])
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
    start_dark: bool,
    start_page: Option<usize>,
    _demo_mode: bool,
) {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Desk Panel — Impostazioni")
            .with_inner_size([980.0, 640.0])
            .with_min_inner_size([860.0, 560.0]),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "Desk Panel — Impostazioni",
        options,
        Box::new(move |cc| {
            install_inter_fonts(&cc.egui_ctx);
            Ok(Box::new(DesktopPanelApp::new(dump_path, start_dark, start_page)))
        }),
    );
}
