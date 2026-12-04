use eframe::egui::{
    self, epaint::Shadow, Color32, FontData, FontDefinitions, FontFamily, Mesh, Pos2, Rect,
    Response, RichText, Rounding, Sense, Shape, Stroke, Ui, Vec2,
};

pub const ACCENT_LIGHT_RGB: [(u8, u8, u8); 6] = [
    (0x0A, 0x6C, 0xF0), // Ghiaccio
    (0x0E, 0x7C, 0x5B), // Salvia
    (0xB8, 0x5A, 0x08), // Ambra
    (0x58, 0x42, 0xE3), // Lavanda
    (0x2B, 0x39, 0x4A), // Grafite
    (0x8C, 0x1D, 0x45), // Borgogna
];

pub const ACCENT_DARK_RGB: [(u8, u8, u8); 6] = [
    (0x4C, 0x9B, 0xFF), // Ghiaccio
    (0x2E, 0xB8, 0x8A), // Salvia
    (0xF5, 0x9E, 0x0B), // Ambra
    (0x8B, 0x7E, 0xFF), // Lavanda
    (0x8B, 0xA0, 0xB8), // Grafite
    (0xDF, 0x52, 0x7E), // Borgogna
];

pub const ACCENT_NAMES: [&str; 6] = [
    "Ghiaccio", "Salvia", "Ambra", "Lavanda", "Grafite", "Borgogna",
];

#[derive(Clone, Copy)]
pub struct GlassTheme {
    pub dark: bool,
    pub ink: Color32,
    pub sub: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub ok: Color32,
    pub warm: Color32,
    pub rail_fill: Color32,
    pub rail_active: Color32,
    pub sheet_fill: Color32,
    pub tile_fill: Color32,
    pub edge_border: Color32,
    pub specular_top: Color32,
    pub ambient_shadow: Shadow,
    pub pill_track: Color32,
    pub pill_thumb: Color32,
    pub tonal_fill: Color32,
    pub tonal_hover: Color32,
    pub divider: Color32,
    pub input_fill: Color32,
}

impl GlassTheme {
    /// Bordo di chip, pillole e tessere: in tema scuro nessun bordo (i bordi chiari su fondo
    /// scuro risultavano "bianchi"), in chiaro il filo bianco del vetro.
    pub fn pill_stroke(&self) -> Stroke {
        if self.dark {
            Stroke::NONE
        } else {
            Stroke::new(1.0_f32, self.edge_border)
        }
    }

    pub fn for_accent(dark: bool, accent_idx: i32) -> Self {
        let idx = (accent_idx.clamp(0, 5)) as usize;
        if !dark {
            let (ar, ag, ab) = ACCENT_LIGHT_RGB[idx];
            Self {
                dark: false,
                ink: Color32::from_rgb(0x0E, 0x22, 0x36),
                sub: Color32::from_rgb(0x52, 0x64, 0x79),
                muted: Color32::from_rgb(0x6C, 0x7F, 0x95),
                accent: Color32::from_rgb(ar, ag, ab),
                accent_soft: Color32::from_rgba_unmultiplied(ar, ag, ab, 30),
                ok: Color32::from_rgb(0x16, 0x83, 0x4F),
                warm: Color32::from_rgb(0xA8, 0x4A, 0x08),
                rail_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 162),
                rail_active: Color32::from_rgba_unmultiplied(ar, ag, ab, 32),
                sheet_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 174),
                tile_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 136),
                edge_border: Color32::from_rgba_unmultiplied(255, 255, 255, 232),
                specular_top: Color32::from_rgba_unmultiplied(255, 255, 255, 255),
                ambient_shadow: Shadow {
                    offset: Vec2::new(0.0, 10.0),
                    blur: 28.0,
                    spread: 0.0,
                    color: Color32::from_rgba_unmultiplied(14, 34, 54, 18),
                },
                pill_track: Color32::from_rgba_unmultiplied(14, 34, 54, 18),
                pill_thumb: Color32::WHITE,
                tonal_fill: Color32::from_rgba_unmultiplied(ar, ag, ab, 28),
                tonal_hover: Color32::from_rgba_unmultiplied(ar, ag, ab, 44),
                divider: Color32::from_rgba_unmultiplied(14, 34, 54, 22),
                input_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 210),
            }
        } else {
            let (ar, ag, ab) = ACCENT_DARK_RGB[idx];
            Self {
                dark: true,
                ink: Color32::from_rgb(0xEA, 0xF2, 0xFB),
                sub: Color32::from_rgb(0x97, 0xA9, 0xBF),
                muted: Color32::from_rgb(0x6D, 0x82, 0x9B),
                accent: Color32::from_rgb(ar, ag, ab),
                accent_soft: Color32::from_rgba_unmultiplied(ar, ag, ab, 44),
                ok: Color32::from_rgb(0x3D, 0xD6, 0x8C),
                warm: Color32::from_rgb(0xFF, 0xA0, 0x4D),
                rail_fill: Color32::from_rgba_unmultiplied(17, 29, 46, 206),
                rail_active: Color32::from_rgba_unmultiplied(ar, ag, ab, 46),
                sheet_fill: Color32::from_rgba_unmultiplied(22, 36, 56, 198),
                tile_fill: Color32::from_rgba_unmultiplied(26, 43, 66, 185),
                edge_border: Color32::from_rgba_unmultiplied(255, 255, 255, 12),
                specular_top: Color32::TRANSPARENT,
                ambient_shadow: Shadow {
                    offset: Vec2::new(0.0, 12.0),
                    blur: 30.0,
                    spread: 0.0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, 96),
                },
                pill_track: Color32::from_rgba_unmultiplied(7, 15, 27, 175),
                pill_thumb: Color32::from_rgb(0x23, 0x3A, 0x5B),
                tonal_fill: Color32::from_rgba_unmultiplied(ar, ag, ab, 42),
                tonal_hover: Color32::from_rgba_unmultiplied(ar, ag, ab, 64),
                divider: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
                input_fill: Color32::from_rgba_unmultiplied(10, 20, 35, 200),
            }
        }
    }
}

pub fn install_app_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let xlight_bytes = include_bytes!("../../assets/fonts/GoogleSansFlex-ExtraLight.ttf");
    let light_bytes = include_bytes!("../../assets/fonts/GoogleSansFlex-Light.ttf");
    let reg_bytes = include_bytes!("../../assets/fonts/GoogleSansFlex-Regular.ttf");
    let med_bytes = include_bytes!("../../assets/fonts/GoogleSansFlex-Medium.ttf");

    fonts
        .font_data
        .insert("gsf_xlight".to_owned(), FontData::from_static(xlight_bytes));
    fonts
        .font_data
        .insert("gsf_light".to_owned(), FontData::from_static(light_bytes));
    fonts
        .font_data
        .insert("gsf_regular".to_owned(), FontData::from_static(reg_bytes));
    fonts
        .font_data
        .insert("gsf_medium".to_owned(), FontData::from_static(med_bytes));

    // Font di riserva di egui (emoji, simboli): servono anche ai pesi Light e Medium,
    // altrimenti un carattere assente da Google Sans Flex diventa un quadratino.
    let fallback: Vec<String> = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "gsf_light".to_owned());

    let with_fallback = |primary: &str| {
        let mut v = vec![primary.to_owned()];
        v.extend(fallback.iter().cloned());
        v
    };
    fonts
        .families
        .insert(FontFamily::Name("xlight".into()), with_fallback("gsf_xlight"));
    fonts
        .families
        .insert(FontFamily::Name("light".into()), with_fallback("gsf_light"));
    fonts
        .families
        .insert(FontFamily::Name("regular".into()), with_fallback("gsf_regular"));
    fonts
        .families
        .insert(FontFamily::Name("medium".into()), with_fallback("gsf_medium"));

    ctx.set_fonts(fonts);
}

// Pesi (rivisti il 4 dicembre: egui disegna il testo piu' spesso di un browser):
// 200 per numeri grandi e titoli di pagina; 300 per tutto il resto (titoli delle righe, menu,
// pulsanti, chip, descrizioni, testo senza font esplicito); 400 solo per il nome "Desk Panel"
// e per le etichette maiuscole piccole (11 px, dove il 300 non si legge). 500 non usato.
pub fn font_xlight(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("xlight".into()))
}

pub fn font_light(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("light".into()))
}

pub fn font_reg(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("regular".into()))
}

/// Riservato a titoli particolari (oggi non usato).
#[allow(dead_code)]
pub fn font_med(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("medium".into()))
}

pub fn apply_base_visuals(ctx: &egui::Context, t: &GlassTheme) {
    let mut v = if t.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = t.sheet_fill;
    v.extreme_bg_color = t.input_fill;
    v.override_text_color = Some(t.ink);
    v.widgets.noninteractive.bg_fill = t.tile_fill;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.ink);
    // Il grigio predefinito di egui (separatori, bordo dei campi) in scuro sembrava bianco
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, t.divider);
    v.widgets.inactive.bg_fill = t.input_fill;
    v.widgets.inactive.bg_stroke = if t.dark {
        Stroke::NONE
    } else {
        Stroke::new(1.0_f32, t.divider)
    };
    v.widgets.inactive.rounding = Rounding::same(12.0);
    v.widgets.hovered.bg_fill = t.input_fill;
    v.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, t.accent);
    v.widgets.hovered.rounding = Rounding::same(12.0);
    v.widgets.active.bg_fill = t.input_fill;
    v.widgets.active.bg_stroke = Stroke::new(1.5_f32, t.accent);
    v.widgets.active.rounding = Rounding::same(12.0);
    v.selection.bg_fill = t.accent_soft;
    v.selection.stroke = Stroke::new(1.0_f32, t.accent);
    ctx.set_visuals(v);
}

/// Sfondo atmosferico calibrato sulla palette sezione 5.3 (chiaro ghiaccio / scuro blu notte)
pub fn paint_liquid_backdrop(ctx: &egui::Context, t: &GlassTheme) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());

    const NX: usize = 12;
    const NY: usize = 9;
    let mut mesh = Mesh::default();

    for iy in 0..=NY {
        let vy = iy as f32 / NY as f32;
        for ix in 0..=NX {
            let vx = ix as f32 / NX as f32;
            let pos = Pos2::new(
                rect.left() + vx * rect.width(),
                rect.top() + vy * rect.height(),
            );

            let d1_sq = (vx - 0.14).powi(2) + (vy - 0.16).powi(2);
            let d2_sq = (vx - 0.85).powi(2) + (vy - 0.86).powi(2);
            let g1 = (-d1_sq * 5.0).exp();
            let g2 = (-d2_sq * 4.5).exp();

            let col = if !t.dark {
                // #EDF5FC -> #DDEBF8 con radiali #CDE5FA / #BCD9F5
                let base_r = 237.0 - 16.0 * (vx * 0.4 + vy * 0.6);
                let base_g = 245.0 - 10.0 * (vx * 0.4 + vy * 0.6);
                let base_b = 252.0 - 4.0 * (vx * 0.4 + vy * 0.6);
                let r = (base_r - 32.0 * g1 - 24.0 * g2).clamp(0.0, 255.0) as u8;
                let g = (base_g - 14.0 * g1 - 12.0 * g2).clamp(0.0, 255.0) as u8;
                let b = (base_b - 2.0 * g1 - 2.0 * g2).clamp(0.0, 255.0) as u8;
                Color32::from_rgb(r, g, b)
            } else {
                // #08111F -> #0B192C con radiali #173A63 / #10304F
                let base_r = 8.0 + 3.0 * (vx * 0.5 + vy * 0.5);
                let base_g = 17.0 + 8.0 * (vx * 0.5 + vy * 0.5);
                let base_b = 31.0 + 13.0 * (vx * 0.5 + vy * 0.5);
                let r = (base_r + 15.0 * g1 + 8.0 * g2).clamp(0.0, 255.0) as u8;
                let g = (base_g + 38.0 * g1 + 24.0 * g2).clamp(0.0, 255.0) as u8;
                let b = (base_b + 66.0 * g1 + 42.0 * g2).clamp(0.0, 255.0) as u8;
                Color32::from_rgb(r, g, b)
            };

            mesh.colored_vertex(pos, col);
        }
    }

    let stride = (NX + 1) as u32;
    for iy in 0..(NY as u32) {
        for ix in 0..(NX as u32) {
            let i0 = iy * stride + ix;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            mesh.add_triangle(i0, i1, i2);
            mesh.add_triangle(i1, i3, i2);
        }
    }
    painter.add(Shape::mesh(mesh));
}

pub fn draw_specular_rim(painter: &egui::Painter, rect: Rect, radius: f32, t: &GlassTheme) {
    let x0 = rect.left() + radius * 0.8;
    let x1 = rect.right() - radius * 0.8;
    if x1 > x0 {
        let y = rect.top() + 0.75;
        painter.line_segment(
            [Pos2::new(x0, y), Pos2::new(x1, y)],
            Stroke::new(1.2_f32, t.specular_top),
        );
    }
}

pub fn glass_card<R>(ui: &mut Ui, t: &GlassTheme, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    glass_card_pad(ui, t, egui::Margin::symmetric(22.0, 18.0), 24.0, add_contents)
}

pub fn glass_card_pad<R>(
    ui: &mut Ui,
    t: &GlassTheme,
    margin: egui::Margin,
    radius: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    let target_w = (ui.available_width() - margin.left - margin.right).max(60.0);
    let resp = egui::Frame::none()
        .fill(t.sheet_fill)
        .stroke(Stroke::new(1.0_f32, t.edge_border))
        .rounding(Rounding::same(radius))
        .shadow(t.ambient_shadow)
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(target_w);
                ui.set_max_width(target_w);
                add_contents(ui)
            })
            .inner
        });
    draw_specular_rim(ui.painter(), resp.response.rect, radius, t);
    resp.inner
}

pub fn section_eyebrow(ui: &mut Ui, t: &GlassTheme, label: &str) {
    ui.label(
        RichText::new(label.to_uppercase())
            .font(font_reg(11.0))
            .color(t.muted),
    );
}

pub fn thin_divider(ui: &mut Ui, t: &GlassTheme) {
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, t.divider),
    );
    ui.add_space(8.0);
}

/// Riga raggruppata stile iOS/Material 3 con titolo, descrizione opzionale e divisore opzionale
pub fn group_row(
    ui: &mut Ui,
    t: &GlassTheme,
    title: &str,
    desc: &str,
    divider_below: bool,
    add_right: impl FnOnce(&mut Ui),
) {
    let full_w = ui.available_width();
    let min_h = if desc.is_empty() { 26.0 } else { 36.0 };
    ui.allocate_ui_with_layout(
        Vec2::new(full_w, min_h),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            add_right(ui);
            ui.add_space(12.0);
            let rem_w = ui.available_width().max(80.0);
            ui.allocate_ui_with_layout(
                Vec2::new(rem_w, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(rem_w);
                    ui.spacing_mut().item_spacing.y = 2.5;
                    ui.label(RichText::new(title).font(font_light(14.0)).color(t.ink));
                    if !desc.is_empty() {
                        ui.label(RichText::new(desc).font(font_light(12.0)).color(t.sub));
                    }
                },
            );
        },
    );
    if divider_below {
        thin_divider(ui, t);
    }
}

pub fn m3_switch(ui: &mut Ui, t: &GlassTheme, on: &mut bool) -> bool {
    let size = Vec2::new(46.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }

    let anim = ui.ctx().animate_bool_responsive(resp.id, *on);
    let bg = if *on {
        t.accent
    } else if t.dark {
        Color32::from_rgb(0x28, 0x3B, 0x54)
    } else {
        Color32::from_rgb(0xC6, 0xD7, 0xEA)
    };

    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(13.0), bg);
    if !*on {
        p.rect_stroke(rect, Rounding::same(13.0), Stroke::new(1.0_f32, t.divider));
    }

    let r = if *on { 9.5 } else { 8.0 };
    let cx = egui::lerp((rect.left() + 13.0)..=(rect.right() - 13.0), anim);
    let center = Pos2::new(cx, rect.center().y);
    p.circle_filled(
        center + Vec2::new(0.0, 1.0),
        r,
        Color32::from_rgba_unmultiplied(0, 16, 40, 32),
    );
    p.circle_filled(center, r, Color32::WHITE);
    changed
}

pub fn m3_segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    t: &GlassTheme,
    current: &mut T,
    options: &[(T, &str)],
) -> bool {
    let mut changed = false;
    let base_id = ui.next_auto_id();
    let pad = 3.0_f32;
    let gap = 3.0_f32;
    let btn_h = 28.0_f32;

    let mut measured = Vec::with_capacity(options.len());
    let mut inner_w = 0.0_f32;
    for (idx, (val, text)) in options.iter().enumerate() {
        let selected = *current == *val;
        let font = font_light(12.4);
        let text_col = if selected { t.ink } else { t.sub };
        let galley = ui.painter().layout_no_wrap((*text).to_owned(), font, text_col);
        let btn_w = (galley.size().x + 22.0).max(50.0);
        if idx > 0 {
            inner_w += gap;
        }
        inner_w += btn_w;
        measured.push((*val, selected, text_col, galley, btn_w));
    }

    let total_sz = Vec2::new(inner_w + pad * 2.0, btn_h + pad * 2.0);
    let (track_rect, _) = ui.allocate_exact_size(total_sz, Sense::hover());
    ui.painter()
        .rect_filled(track_rect, Rounding::same(14.0), t.pill_track);

    let mut x = track_rect.left() + pad;
    for (idx, (val, selected, text_col, galley, btn_w)) in measured.into_iter().enumerate() {
        let rect = Rect::from_min_size(Pos2::new(x, track_rect.top() + pad), Vec2::new(btn_w, btn_h));
        let resp = ui.interact(rect, base_id.with(idx), Sense::click());
        if resp.clicked() && !selected {
            *current = val;
            changed = true;
        }
        if selected {
            ui.painter().rect_filled(
                rect.translate(Vec2::new(0.0, 1.0)),
                Rounding::same(11.0),
                Color32::from_rgba_unmultiplied(12, 34, 68, if t.dark { 72 } else { 16 }),
            );
            ui.painter().rect(rect, Rounding::same(11.0), t.pill_thumb, t.pill_stroke());
        } else if resp.hovered() {
            ui.painter().rect_filled(
                rect,
                Rounding::same(11.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, if t.dark { 18 } else { 95 }),
            );
        }
        let pos = Pos2::new(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(pos, galley, text_col);
        x += btn_w + gap;
    }

    changed
}

pub fn m3_slider_i32(
    ui: &mut Ui,
    t: &GlassTheme,
    value: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    width: f32,
) -> bool {
    let min_v = *range.start() as f32;
    let max_v = *range.end() as f32;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click_and_drag());

    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let frac = ((pos.x - (rect.left() + 9.0)) / (rect.width() - 18.0)).clamp(0.0, 1.0);
            *value = (min_v + frac * (max_v - min_v)).round() as i32;
        }
    }

    let frac = ((*value as f32 - min_v) / (max_v - min_v)).clamp(0.0, 1.0);
    let track = Rect::from_center_size(rect.center(), Vec2::new(rect.width() - 18.0, 6.0));
    let p = ui.painter();
    p.rect_filled(track, Rounding::same(3.0), t.pill_track);

    let fill_w = (track.width() * frac).max(4.0);
    let fill_rect = Rect::from_min_size(track.min, Vec2::new(fill_w, track.height()));
    p.rect_filled(fill_rect, Rounding::same(3.0), t.accent);

    let knob_x = track.left() + track.width() * frac;
    let knob_c = Pos2::new(knob_x, track.center().y);
    p.circle_filled(
        knob_c + Vec2::new(0.0, 1.5),
        8.5,
        Color32::from_rgba_unmultiplied(10, 30, 60, 34),
    );
    p.circle_filled(knob_c, 8.0, Color32::WHITE);
    p.circle_stroke(knob_c, 8.0, Stroke::new(2.0_f32, t.accent));

    resp.drag_stopped() || resp.clicked()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BtnStyle {
    Filled,
    Tonal,
    Text,
}

pub fn m3_button(ui: &mut Ui, t: &GlassTheme, text: &str, style: BtnStyle) -> Response {
    let font = font_light(12.8);
    let fg = match style {
        BtnStyle::Filled => Color32::WHITE,
        BtnStyle::Tonal => t.accent,
        BtnStyle::Text => t.sub,
    };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    let pad_x = if style == BtnStyle::Text { 16.0 } else { 28.0 };
    let sz = Vec2::new(galley.size().x + pad_x, 34.0);
    let (rect, resp) = ui.allocate_exact_size(sz, Sense::click());

    let fill = match style {
        BtnStyle::Filled => {
            if resp.hovered() {
                Color32::from_rgba_unmultiplied(
                    t.accent.r().saturating_add(16),
                    t.accent.g().saturating_add(14),
                    t.accent.b().saturating_add(14),
                    255,
                )
            } else {
                t.accent
            }
        }
        BtnStyle::Tonal => {
            if resp.hovered() {
                t.tonal_hover
            } else {
                t.tonal_fill
            }
        }
        BtnStyle::Text => {
            if resp.hovered() {
                t.pill_track
            } else {
                Color32::TRANSPARENT
            }
        }
    };

    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, Rounding::same(17.0), fill);
    }
    let pos = Pos2::new(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(pos, galley, fg);
    resp
}

pub fn status_chip(ui: &mut Ui, t: &GlassTheme, dot: Color32, text: &str) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font_light(12.0), t.ink);
    let sz = Vec2::new(galley.size().x + 30.0, 28.0);
    let (rect, _) = ui.allocate_exact_size(sz, Sense::hover());
    ui.painter().rect(rect, Rounding::same(14.0), t.tile_fill, t.pill_stroke());
    let dc = Pos2::new(rect.left() + 12.0, rect.center().y);
    ui.painter().circle_filled(dc, 4.0, dot);
    ui.painter().galley(
        Pos2::new(rect.left() + 21.0, rect.center().y - galley.size().y * 0.5),
        galley,
        t.ink,
    );
}

/// Anteprima vettoriale in miniatura della board 800x480 che riflette tema e accento scelti
pub fn draw_board_mini_preview(ui: &mut Ui, w: f32, preview_dark: bool, accent_idx: i32) {
    let h = w * 0.60; // 800:480
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let pt = GlassTheme::for_accent(preview_dark, accent_idx);

    let p = ui.painter();
    let frame_bg = if preview_dark {
        Color32::from_rgb(0x0B, 0x16, 0x26)
    } else {
        Color32::from_rgb(0xE8, 0xF2, 0xFC)
    };
    p.rect(
        rect,
        Rounding::same(14.0),
        frame_bg,
        Stroke::new(1.5_f32, pt.edge_border),
    );

    let pad = rect.width() * 0.032;
    let gap = rect.width() * 0.022;
    let top_y = rect.top() + pad;
    let top_h = rect.height() * 0.44;
    let col_w = (rect.width() - pad * 2.0 - gap * 2.0) / 3.0;

    // 3 cards fila superiore (CPU, GPU, Media/Ora)
    for c in 0..3 {
        let cr = Rect::from_min_size(
            Pos2::new(rect.left() + pad + c as f32 * (col_w + gap), top_y),
            Vec2::new(col_w, top_h),
        );
        p.rect(cr, Rounding::same(8.0), pt.sheet_fill, Stroke::new(1.0_f32, pt.edge_border));
        // Accento gauge / pillola
        if c < 2 {
            let center = Pos2::new(cr.center().x, cr.center().y + 2.0);
            let rad = (cr.height() * 0.27).min(24.0);
            p.circle_stroke(center, rad, Stroke::new(3.2_f32, pt.pill_track));
            p.circle_stroke(
                center,
                rad,
                Stroke::new(3.2_f32, if c == 0 { pt.accent } else { pt.ok }),
            );
        } else {
            let bar = Rect::from_min_size(
                Pos2::new(cr.left() + 8.0, cr.center().y + 6.0),
                Vec2::new(cr.width() - 16.0, 4.0),
            );
            p.rect_filled(bar, Rounding::same(2.0), pt.accent);
        }
    }

    // 2 card inferiori (RAM + Meteo)
    let bot_y = top_y + top_h + gap;
    let bot_h = rect.height() * 0.24;
    let half_w = (rect.width() - pad * 2.0 - gap) * 0.5;
    for c in 0..2 {
        let cr = Rect::from_min_size(
            Pos2::new(rect.left() + pad + c as f32 * (half_w + gap), bot_y),
            Vec2::new(half_w, bot_h),
        );
        p.rect(cr, Rounding::same(8.0), pt.sheet_fill, Stroke::new(1.0_f32, pt.edge_border));
        let bar = Rect::from_min_size(
            Pos2::new(cr.left() + 8.0, cr.center().y + 3.0),
            Vec2::new((cr.width() - 16.0) * 0.6, 3.5),
        );
        p.rect_filled(bar, Rounding::same(2.0), pt.accent);
    }

    // Dock a pillola inferiore
    let dock_w = rect.width() * 0.42;
    let dock_h = rect.height() * 0.115;
    let dock = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.bottom() - pad - dock_h * 0.5),
        Vec2::new(dock_w, dock_h),
    );
    p.rect(
        dock,
        Rounding::same(dock_h * 0.5),
        pt.sheet_fill,
        Stroke::new(1.0_f32, pt.edge_border),
    );
    for i in 0..6 {
        let ix = dock.left() + dock.width() * (0.12 + i as f32 * 0.152);
        let col = if i == 0 { pt.accent } else { pt.muted };
        p.circle_filled(Pos2::new(ix, dock.center().y), if i == 0 { 4.5 } else { 2.4 }, col);
    }
}
