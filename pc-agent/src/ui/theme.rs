use eframe::egui::{
    self, epaint::Shadow, Color32, FontData, FontDefinitions, FontFamily, Mesh, Pos2, Rect,
    Response, RichText, Rounding, Sense, Shape, Stroke, Ui, Vec2,
};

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
    pub danger: Color32,
    pub rail_fill: Color32,
    pub rail_active: Color32,
    pub sheet_fill: Color32,
    pub edge_border: Color32,
    pub specular_top: Color32,
    pub ambient_shadow: Shadow,
    pub pill_track: Color32,
    pub pill_thumb: Color32,
    pub surface_tint: Color32,
    pub divider: Color32,
}

impl GlassTheme {
    pub fn light() -> Self {
        Self {
            dark: false,
            ink: Color32::from_rgb(0x0B, 0x1D, 0x32),
            sub: Color32::from_rgb(0x49, 0x60, 0x7A),
            muted: Color32::from_rgb(0x6E, 0x85, 0xA0),
            accent: Color32::from_rgb(0x0A, 0x6C, 0xF0),
            accent_soft: Color32::from_rgba_unmultiplied(10, 108, 240, 26),
            ok: Color32::from_rgb(0x10, 0x92, 0x56),
            warm: Color32::from_rgb(0xD4, 0x6B, 0x08),
            danger: Color32::from_rgb(0xDC, 0x26, 0x26),
            // Vetro traslucido calibrato (74%) che lascia trasparire gli aloni azzurri sottostanti
            rail_fill: Color32::from_rgba_unmultiplied(245, 250, 255, 178),
            rail_active: Color32::from_rgba_unmultiplied(255, 255, 255, 245),
            sheet_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 192),
            edge_border: Color32::from_rgba_unmultiplied(255, 255, 255, 235),
            specular_top: Color32::from_rgba_unmultiplied(255, 255, 255, 255),
            ambient_shadow: Shadow {
                offset: Vec2::new(0.0, 8.0),
                blur: 24.0,
                spread: 0.0,
                color: Color32::from_rgba_unmultiplied(20, 56, 102, 18),
            },
            pill_track: Color32::from_rgba_unmultiplied(18, 52, 92, 18),
            pill_thumb: Color32::WHITE,
            surface_tint: Color32::from_rgba_unmultiplied(255, 255, 255, 145),
            divider: Color32::from_rgba_unmultiplied(15, 42, 76, 18),
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            ink: Color32::from_rgb(0xF3, 0xF8, 0xFF),
            sub: Color32::from_rgb(0x9C, 0xB2, 0xCD),
            muted: Color32::from_rgb(0x6C, 0x84, 0xA2),
            accent: Color32::from_rgb(0x4C, 0x9B, 0xFF),
            accent_soft: Color32::from_rgba_unmultiplied(76, 155, 255, 38),
            ok: Color32::from_rgb(0x3D, 0xD6, 0x8C),
            warm: Color32::from_rgb(0xF5, 0xA0, 0x46),
            danger: Color32::from_rgb(0xEF, 0x44, 0x44),
            rail_fill: Color32::from_rgba_unmultiplied(18, 30, 49, 188),
            rail_active: Color32::from_rgba_unmultiplied(40, 66, 104, 215),
            sheet_fill: Color32::from_rgba_unmultiplied(20, 33, 54, 196),
            edge_border: Color32::from_rgba_unmultiplied(255, 255, 255, 30),
            specular_top: Color32::from_rgba_unmultiplied(255, 255, 255, 76),
            ambient_shadow: Shadow {
                offset: Vec2::new(0.0, 10.0),
                blur: 28.0,
                spread: 0.0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 95),
            },
            pill_track: Color32::from_rgba_unmultiplied(6, 13, 24, 155),
            pill_thumb: Color32::from_rgb(0x2A, 0x45, 0x6C),
            surface_tint: Color32::from_rgba_unmultiplied(255, 255, 255, 11),
            divider: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
        }
    }
}

pub fn install_inter_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let reg_bytes = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
    let med_bytes = include_bytes!("../../assets/fonts/Inter-Medium.ttf");
    let semi_bytes = include_bytes!("../../assets/fonts/Inter-SemiBold.ttf");

    fonts
        .font_data
        .insert("inter_regular".to_owned(), FontData::from_static(reg_bytes));
    fonts
        .font_data
        .insert("inter_medium".to_owned(), FontData::from_static(med_bytes));
    fonts
        .font_data
        .insert("inter_semibold".to_owned(), FontData::from_static(semi_bytes));

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter_regular".to_owned());

    fonts
        .families
        .insert(FontFamily::Name("medium".into()), vec!["inter_medium".to_owned()]);
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), vec!["inter_semibold".to_owned()]);

    ctx.set_fonts(fonts);
}

pub fn font_med(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("medium".into()))
}

pub fn font_semi(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn apply_base_visuals(ctx: &egui::Context, t: &GlassTheme) {
    let mut v = if t.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = t.sheet_fill;
    v.override_text_color = Some(t.ink);
    v.widgets.noninteractive.bg_fill = t.surface_tint;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.ink);
    v.widgets.inactive.bg_fill = t.surface_tint;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, t.divider);
    v.widgets.inactive.rounding = Rounding::same(10.0);
    v.widgets.hovered.bg_fill = t.surface_tint;
    v.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, t.accent);
    v.widgets.hovered.rounding = Rounding::same(10.0);
    v.widgets.active.bg_fill = t.surface_tint;
    v.widgets.active.bg_stroke = Stroke::new(1.5_f32, t.accent);
    v.widgets.active.rounding = Rounding::same(10.0);
    v.selection.bg_fill = t.accent_soft;
    v.selection.stroke = Stroke::new(1.0_f32, t.accent);
    ctx.set_visuals(v);
}

/// Fondale atmosferico continuo (griglia bilineare 10x8 interpolata via GPU: zero banding concentrico!)
pub fn paint_liquid_backdrop(ctx: &egui::Context, t: &GlassTheme) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());

    const NX: usize = 10;
    const NY: usize = 8;
    let mut mesh = Mesh::default();

    for iy in 0..=NY {
        let vy = iy as f32 / NY as f32;
        for ix in 0..=NX {
            let vx = ix as f32 / NX as f32;
            let pos = Pos2::new(
                rect.left() + vx * rect.width(),
                rect.top() + vy * rect.height(),
            );

            // Due sorgenti di luce atmosferica (in alto a sinistra e in basso a destra)
            let d1_sq = (vx - 0.16).powi(2) + (vy - 0.18).powi(2);
            let d2_sq = (vx - 0.86).powi(2) + (vy - 0.84).powi(2);
            let g1 = (-d1_sq * 5.2).exp();
            let g2 = (-d2_sq * 4.6).exp();

            let col = if !t.dark {
                let base_r = 237.0 - 26.0 * (1.0 - vx) * (1.0 - vy);
                let base_g = 245.0 - 14.0 * (1.0 - vx) * (1.0 - vy);
                let r = (base_r - 36.0 * g1 - 22.0 * g2).clamp(0.0, 255.0) as u8;
                let g = (base_g - 14.0 * g1 - 8.0 * g2).clamp(0.0, 255.0) as u8;
                let b = 253_u8;
                Color32::from_rgb(r, g, b)
            } else {
                let base_r = 8.0 + 6.0 * vx;
                let base_g = 16.0 + 11.0 * vy;
                let base_b = 30.0 + 16.0 * (vx * 0.5 + vy * 0.5);
                let r = (base_r + 14.0 * g1 + 10.0 * g2).clamp(0.0, 255.0) as u8;
                let g = (base_g + 34.0 * g1 + 26.0 * g2).clamp(0.0, 255.0) as u8;
                let b = (base_b + 68.0 * g1 + 52.0 * g2).clamp(0.0, 255.0) as u8;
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

/// Disegna il riflesso speculare superiore tipico del materiale Apple Liquid Glass
pub fn draw_specular_rim(painter: &egui::Painter, rect: Rect, radius: f32, t: &GlassTheme) {
    let x0 = rect.left() + radius * 0.85;
    let x1 = rect.right() - radius * 0.85;
    if x1 > x0 {
        let y = rect.top() + 0.75;
        painter.line_segment(
            [Pos2::new(x0, y), Pos2::new(x1, y)],
            Stroke::new(1.35_f32, t.specular_top),
        );
    }
}

/// Foglio / Card primaria in vetro liquido con raggio concentrico (r = 20) e riflesso speculare
pub fn glass_card<R>(ui: &mut Ui, t: &GlassTheme, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let target_w = (ui.available_width() - 44.0).max(80.0);
    let resp = egui::Frame::none()
        .fill(t.sheet_fill)
        .stroke(Stroke::new(1.0_f32, t.edge_border))
        .rounding(Rounding::same(20.0))
        .shadow(t.ambient_shadow)
        .inner_margin(egui::Margin::symmetric(22.0, 18.0))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(target_w);
                ui.set_max_width(target_w);
                add_contents(ui)
            })
            .inner
        });
    draw_specular_rim(ui.painter(), resp.response.rect, 20.0, t);
    resp.inner
}

pub fn section_eyebrow(ui: &mut Ui, t: &GlassTheme, label: &str) {
    ui.label(
        RichText::new(label.to_uppercase())
            .font(font_semi(10.5))
            .color(t.muted),
    );
}

pub fn thin_divider(ui: &mut Ui, t: &GlassTheme) {
    ui.add_space(9.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, t.divider),
    );
    ui.add_space(9.0);
}

/// Riga d'impostazione minimale a due colonne (Titolo + Descrizione a sinistra, Controllo a destra)
pub fn setting_row(
    ui: &mut Ui,
    t: &GlassTheme,
    title: &str,
    desc: &str,
    add_right: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(RichText::new(title).font(font_med(14.2)).color(t.ink));
            ui.label(RichText::new(desc).size(12.2).color(t.sub));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add_right);
    });
}

/// Interruttore a capsula in stile Liquid Glass
pub fn glass_switch(ui: &mut Ui, t: &GlassTheme, on: &mut bool) -> bool {
    let size = Vec2::new(44.0, 25.0);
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
    p.rect_filled(rect, Rounding::same(12.5), bg);

    let r = 9.5;
    let cx = egui::lerp((rect.left() + 12.5)..=(rect.right() - 12.5), anim);
    let center = Pos2::new(cx, rect.center().y);
    p.circle_filled(
        center + Vec2::new(0.0, 1.2),
        r,
        Color32::from_rgba_unmultiplied(0, 20, 50, 36),
    );
    p.circle_filled(center, r, Color32::WHITE);
    changed
}

/// Selettore a capsula concentrica (r esterno = 12, r interno = 9) compatibile LTR e RTL
pub fn segmented_pills<T: Copy + PartialEq>(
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
        let font = if selected { font_semi(12.5) } else { font_med(12.5) };
        let text_col = if selected { t.ink } else { t.sub };
        let galley = ui.painter().layout_no_wrap((*text).to_owned(), font, text_col);
        let btn_w = (galley.size().x + 24.0).max(54.0);
        if idx > 0 {
            inner_w += gap;
        }
        inner_w += btn_w;
        measured.push((*val, selected, text_col, galley, btn_w));
    }

    let total_sz = Vec2::new(inner_w + pad * 2.0, btn_h + pad * 2.0);
    let (track_rect, _) = ui.allocate_exact_size(total_sz, Sense::hover());
    ui.painter()
        .rect_filled(track_rect, Rounding::same(12.0), t.pill_track);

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
                rect.translate(Vec2::new(0.0, 1.5)),
                Rounding::same(9.0),
                Color32::from_rgba_unmultiplied(12, 36, 72, if t.dark { 70 } else { 16 }),
            );
            ui.painter().rect(
                rect,
                Rounding::same(9.0),
                t.pill_thumb,
                Stroke::new(1.0_f32, t.edge_border),
            );
        } else if resp.hovered() {
            ui.painter().rect_filled(
                rect,
                Rounding::same(9.0),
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

/// Slider lineare sottile in stile Liquid Glass
pub fn glass_slider_i32(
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
        9.0,
        Color32::from_rgba_unmultiplied(10, 30, 60, 38),
    );
    p.circle_filled(knob_c, 8.5, Color32::WHITE);
    p.circle_stroke(knob_c, 8.5, Stroke::new(2.0_f32, t.accent));

    resp.drag_stopped() || resp.clicked()
}

/// Pulsante a capsula arrotondata Liquid Glass
pub fn glass_button(ui: &mut Ui, t: &GlassTheme, text: &str, primary: bool) -> Response {
    let font = font_med(12.6);
    let fg = if primary { Color32::WHITE } else { t.ink };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    let sz = Vec2::new(galley.size().x + 28.0, 33.0);
    let (rect, resp) = ui.allocate_exact_size(sz, Sense::click());

    let fill = if primary {
        if resp.hovered() {
            Color32::from_rgb(0x1E, 0x7B, 0xFA)
        } else {
            t.accent
        }
    } else if resp.hovered() {
        t.pill_thumb
    } else {
        t.surface_tint
    };

    let stroke = if primary {
        Stroke::NONE
    } else {
        Stroke::new(1.0_f32, t.edge_border)
    };

    ui.painter().rect(rect, Rounding::same(11.0), fill, stroke);
    let pos = Pos2::new(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(pos, galley, fg);
    resp
}
