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
    pub card_fill: Color32,
    pub card_border: Color32,
    pub card_shadow: Shadow,
    pub sidebar_fill: Color32,
    pub sidebar_active: Color32,
    pub pill_track: Color32,
    pub pill_thumb: Color32,
    pub input_fill: Color32,
    pub divider: Color32,
}

impl GlassTheme {
    pub fn light() -> Self {
        Self {
            dark: false,
            ink: Color32::from_rgb(0x0E, 0x22, 0x38),
            sub: Color32::from_rgb(0x4E, 0x64, 0x7E),
            muted: Color32::from_rgb(0x7A, 0x8F, 0xA8),
            accent: Color32::from_rgb(0x0A, 0x6C, 0xF0),
            accent_soft: Color32::from_rgba_premultiplied(10, 108, 240, 24),
            ok: Color32::from_rgb(0x12, 0x94, 0x58),
            warm: Color32::from_rgb(0xD4, 0x6B, 0x08),
            danger: Color32::from_rgb(0xDC, 0x26, 0x26),
            card_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 206),
            card_border: Color32::from_rgba_unmultiplied(255, 255, 255, 248),
            card_shadow: Shadow {
                offset: Vec2::new(0.0, 6.0),
                blur: 20.0,
                spread: 0.0,
                color: Color32::from_rgba_unmultiplied(24, 58, 98, 16),
            },
            sidebar_fill: Color32::from_rgba_unmultiplied(205, 226, 248, 168),
            sidebar_active: Color32::WHITE,
            pill_track: Color32::from_rgba_unmultiplied(212, 227, 244, 215),
            pill_thumb: Color32::WHITE,
            input_fill: Color32::from_rgba_unmultiplied(244, 249, 254, 235),
            divider: Color32::from_rgba_unmultiplied(185, 206, 228, 95),
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            ink: Color32::from_rgb(0xEC, 0xF3, 0xFC),
            sub: Color32::from_rgb(0x95, 0xAB, 0xC4),
            muted: Color32::from_rgb(0x64, 0x7B, 0x96),
            accent: Color32::from_rgb(0x4C, 0x9B, 0xFF),
            accent_soft: Color32::from_rgba_unmultiplied(76, 155, 255, 36),
            ok: Color32::from_rgb(0x3D, 0xD6, 0x8C),
            warm: Color32::from_rgb(0xF5, 0xA0, 0x46),
            danger: Color32::from_rgb(0xEF, 0x44, 0x44),
            card_fill: Color32::from_rgba_unmultiplied(19, 32, 52, 210),
            card_border: Color32::from_rgba_unmultiplied(255, 255, 255, 28),
            card_shadow: Shadow {
                offset: Vec2::new(0.0, 8.0),
                blur: 24.0,
                spread: 0.0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 90),
            },
            sidebar_fill: Color32::from_rgba_unmultiplied(12, 22, 36, 215),
            sidebar_active: Color32::from_rgba_unmultiplied(32, 52, 82, 235),
            pill_track: Color32::from_rgba_unmultiplied(12, 21, 35, 220),
            pill_thumb: Color32::from_rgb(0x25, 0x3D, 0x61),
            input_fill: Color32::from_rgba_unmultiplied(13, 23, 38, 230),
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
    v.window_fill = t.card_fill;
    v.override_text_color = Some(t.ink);
    v.widgets.noninteractive.bg_fill = t.input_fill;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.ink);
    v.widgets.inactive.bg_fill = t.input_fill;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, t.divider);
    v.widgets.inactive.rounding = Rounding::same(9.0);
    v.widgets.hovered.bg_fill = t.input_fill;
    v.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, t.accent);
    v.widgets.hovered.rounding = Rounding::same(9.0);
    v.widgets.active.bg_fill = t.input_fill;
    v.widgets.active.bg_stroke = Stroke::new(1.5_f32, t.accent);
    v.widgets.active.rounding = Rounding::same(9.0);
    v.selection.bg_fill = t.accent_soft;
    v.selection.stroke = Stroke::new(1.0_f32, t.accent);
    ctx.set_visuals(v);
}

/// Dipinge il fondale atmosferico morbido "Liquid Glass" (gradiente ghiaccio-cielo a 4 vertici)
pub fn paint_liquid_backdrop(ctx: &egui::Context, t: &GlassTheme) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());

    let (tl, tr, bl, br) = if !t.dark {
        (
            Color32::from_rgb(0xCA, 0xE2, 0xFA),
            Color32::from_rgb(0xE8, 0xF2, 0xFC),
            Color32::from_rgb(0xDF, 0xED, 0xFA),
            Color32::from_rgb(0xF3, 0xF8, 0xFD),
        )
    } else {
        (
            Color32::from_rgb(0x08, 0x13, 0x24),
            Color32::from_rgb(0x0D, 0x1E, 0x36),
            Color32::from_rgb(0x0A, 0x16, 0x28),
            Color32::from_rgb(0x11, 0x24, 0x3F),
        )
    };

    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), tl);
    mesh.colored_vertex(rect.right_top(), tr);
    mesh.colored_vertex(rect.left_bottom(), bl);
    mesh.colored_vertex(rect.right_bottom(), br);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(Shape::mesh(mesh));
}

/// Contenitore Card Liquid Glass traslucido con bordo speculare bianco e ombra morbida
pub fn glass_card<R>(ui: &mut Ui, t: &GlassTheme, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let target_w = (ui.available_width() - 40.0).max(80.0);
    egui::Frame::none()
        .fill(t.card_fill)
        .stroke(Stroke::new(1.0_f32, t.card_border))
        .rounding(Rounding::same(16.0))
        .shadow(t.card_shadow)
        .inner_margin(egui::Margin::symmetric(20.0, 16.0))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(target_w);
                ui.set_max_width(target_w);
                add_contents(ui)
            })
            .inner
        })
        .inner
}

pub fn section_eyebrow(ui: &mut Ui, t: &GlassTheme, label: &str) {
    ui.label(
        RichText::new(label.to_uppercase())
            .font(font_semi(10.5))
            .color(t.muted),
    );
}

pub fn thin_divider(ui: &mut Ui, t: &GlassTheme) {
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, t.divider),
    );
    ui.add_space(6.0);
}

/// Interruttore iOS / Liquid Glass animato e pulito
pub fn glass_switch(ui: &mut Ui, t: &GlassTheme, on: &mut bool) -> bool {
    let size = Vec2::new(42.0, 24.0);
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
        Color32::from_rgb(0xCD, 0xDC, 0xEC)
    };

    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(12.0), bg);

    let r = 9.0;
    let cx = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), anim);
    let center = Pos2::new(cx, rect.center().y);
    p.circle_filled(
        center + Vec2::new(0.0, 1.0),
        r,
        Color32::from_rgba_unmultiplied(0, 20, 50, 32),
    );
    p.circle_filled(center, r, Color32::WHITE);
    changed
}

/// Selettore a pillola segmentata in stile Liquid Glass (compatibile sia con layout LTR sia RTL)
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
    let btn_h = 27.0_f32;

    let mut measured = Vec::with_capacity(options.len());
    let mut inner_w = 0.0_f32;
    for (idx, (val, text)) in options.iter().enumerate() {
        let selected = *current == *val;
        let font = if selected { font_semi(12.5) } else { font_med(12.5) };
        let text_col = if selected { t.ink } else { t.sub };
        let galley = ui.painter().layout_no_wrap((*text).to_owned(), font, text_col);
        let btn_w = (galley.size().x + 22.0).max(52.0);
        if idx > 0 {
            inner_w += gap;
        }
        inner_w += btn_w;
        measured.push((*val, selected, text_col, galley, btn_w));
    }

    let total_sz = Vec2::new(inner_w + pad * 2.0, btn_h + pad * 2.0);
    let (track_rect, _) = ui.allocate_exact_size(total_sz, Sense::hover());
    ui.painter()
        .rect_filled(track_rect, Rounding::same(10.0), t.pill_track);

    let mut x = track_rect.left() + pad;
    for (idx, (val, selected, text_col, galley, btn_w)) in measured.into_iter().enumerate() {
        let rect = Rect::from_min_size(Pos2::new(x, track_rect.top() + pad), Vec2::new(btn_w, btn_h));
        let resp = ui.interact(rect, base_id.with(idx), Sense::click());
        if resp.clicked() && !selected {
            *current = val;
            changed = true;
        }
        if selected {
            ui.painter().rect(
                rect,
                Rounding::same(7.5),
                t.pill_thumb,
                Stroke::new(1.0_f32, t.card_border),
            );
        } else if resp.hovered() {
            ui.painter().rect_filled(
                rect,
                Rounding::same(7.5),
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

/// Slider lineare personalizzato Liquid Glass (restituisce true al rilascio o clic)
pub fn glass_slider_i32(
    ui: &mut Ui,
    t: &GlassTheme,
    value: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    width: f32,
) -> bool {
    let min_v = *range.start() as f32;
    let max_v = *range.end() as f32;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click_and_drag());

    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let frac = ((pos.x - (rect.left() + 8.0)) / (rect.width() - 16.0)).clamp(0.0, 1.0);
            *value = (min_v + frac * (max_v - min_v)).round() as i32;
        }
    }

    let frac = ((*value as f32 - min_v) / (max_v - min_v)).clamp(0.0, 1.0);
    let track = Rect::from_center_size(rect.center(), Vec2::new(rect.width() - 16.0, 6.0));
    let p = ui.painter();
    p.rect_filled(track, Rounding::same(3.0), t.pill_track);

    let fill_w = (track.width() * frac).max(4.0);
    let fill_rect = Rect::from_min_size(track.min, Vec2::new(fill_w, track.height()));
    p.rect_filled(fill_rect, Rounding::same(3.0), t.accent);

    let thumb_c = Pos2::new(track.left() + track.width() * frac, track.center().y);
    p.circle_filled(
        thumb_c + Vec2::new(0.0, 1.5),
        9.0,
        Color32::from_rgba_unmultiplied(10, 45, 95, 38),
    );
    p.circle(thumb_c, 8.5, Color32::WHITE, Stroke::new(2.2_f32, t.accent));

    resp.drag_stopped() || resp.clicked()
}

/// Pulsante primario o secondario in stile pillola Liquid Glass
pub fn glass_button(ui: &mut Ui, t: &GlassTheme, label: &str, primary: bool) -> Response {
    let font = font_med(12.8);
    let fg = if primary { Color32::WHITE } else { t.ink };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    let sz = Vec2::new(galley.size().x + 26.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(sz, Sense::click());

    let fill = if primary {
        if resp.hovered() {
            Color32::from_rgb(0x1D, 0x7B, 0xFA)
        } else {
            t.accent
        }
    } else if resp.hovered() {
        Color32::from_rgba_unmultiplied(255, 255, 255, if t.dark { 35 } else { 245 })
    } else {
        t.pill_thumb
    };

    let border = if primary {
        Stroke::NONE
    } else {
        Stroke::new(1.0_f32, t.divider)
    };

    ui.painter().rect(rect, Rounding::same(9.5), fill, border);
    let pos = Pos2::new(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(pos, galley, fg);
    resp
}
