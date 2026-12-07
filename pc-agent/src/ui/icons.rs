use eframe::egui::{Color32, Painter, Pos2, Rect, Rounding, Shape, Stroke, Vec2};

/// Marchio geometrico minimale "Desk Panel"
pub fn draw_brand_mark(p: &Painter, rect: Rect, primary: Color32, secondary: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.42;
    let w = (s * 0.34).max(2.8);

    p.line_segment(
        [
            Pos2::new(c.x - s * 0.58, c.y + s * 0.48),
            Pos2::new(c.x - s * 0.04, c.y - s * 0.48),
        ],
        Stroke::new(w, primary),
    );
    p.line_segment(
        [
            Pos2::new(c.x + s * 0.04, c.y + s * 0.48),
            Pos2::new(c.x + s * 0.52, c.y - s * 0.28),
        ],
        Stroke::new(w, secondary),
    );
    p.circle_filled(Pos2::new(c.x - s * 0.62, c.y - s * 0.42), w * 0.48, secondary);
    p.circle_filled(Pos2::new(c.x + s * 0.62, c.y - s * 0.52), w * 0.48, primary);
}

/// Pagina 0: Panoramica (griglia bento 2x2)
pub fn icon_grid(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    let r = rect.shrink(rect.width() * 0.16);
    let gap = r.width() * 0.18;
    let cell = (r.width() - gap) * 0.5;
    for row in 0..2 {
        for col in 0..2 {
            let min = Pos2::new(
                r.min.x + col as f32 * (cell + gap),
                r.min.y + row as f32 * (cell + gap),
            );
            p.rect_stroke(Rect::from_min_size(min, Vec2::splat(cell)), Rounding::same(2.3), st);
        }
    }
}

/// Pagina 1: Board STM32MP157
pub fn icon_board(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    let r = rect.shrink(rect.width() * 0.15);
    p.rect_stroke(r, Rounding::same(3.5), st);
    let inner = Rect::from_min_size(
        Pos2::new(r.left() + r.width() * 0.18, r.top() + r.height() * 0.18),
        Vec2::new(r.width() * 0.64, r.height() * 0.48),
    );
    p.rect_stroke(inner, Rounding::same(1.8), st);
    let dy = r.bottom() - r.height() * 0.14;
    p.circle_filled(Pos2::new(r.left() + r.width() * 0.34, dy), 1.3, color);
    p.circle_filled(Pos2::new(r.center().x, dy), 1.3, color);
    p.circle_filled(Pos2::new(r.right() - r.width() * 0.34, dy), 1.3, color);
}

/// Pagina 2: Aspetto (palette)
pub fn icon_palette(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    let r = rect.shrink(rect.width() * 0.15);
    let rad = r.width() * 0.28;
    p.circle_stroke(Pos2::new(r.center().x, r.min.y + rad + 0.5), rad, st);
    p.circle_stroke(Pos2::new(r.min.x + rad + 0.5, r.max.y - rad - 0.5), rad, st);
    p.circle_stroke(Pos2::new(r.max.x - rad - 0.5, r.max.y - rad - 0.5), rad, st);
}

/// Pagina 3: Schermo
pub fn icon_display(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    let r = rect.shrink(rect.width() * 0.14);
    let scr = Rect::from_min_max(r.min, Pos2::new(r.max.x, r.max.y - r.height() * 0.24));
    p.rect_stroke(scr, Rounding::same(3.0), st);
    let sy = r.max.y - 0.5;
    p.line_segment([Pos2::new(r.center().x, scr.max.y), Pos2::new(r.center().x, sy)], st);
    p.line_segment(
        [
            Pos2::new(r.center().x - r.width() * 0.26, sy),
            Pos2::new(r.center().x + r.width() * 0.26, sy),
        ],
        st,
    );
}

/// Pagina 4: Meteo
pub fn icon_weather(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    let r = rect.shrink(rect.width() * 0.15);
    let sun_c = Pos2::new(r.min.x + r.width() * 0.34, r.min.y + r.height() * 0.34);
    p.circle_stroke(sun_c, r.width() * 0.20, st);
    let cloud = Rect::from_min_max(
        Pos2::new(r.min.x + r.width() * 0.16, r.min.y + r.height() * 0.48),
        Pos2::new(r.max.x, r.max.y - r.height() * 0.08),
    );
    p.rect_stroke(cloud, Rounding::same(cloud.height() * 0.48), st);
}

/// Pagina 5: Azioni (fulmine)
pub fn icon_bolt(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    let r = rect.shrink(rect.width() * 0.16);
    let pts = vec![
        Pos2::new(r.min.x + r.width() * 0.56, r.min.y),
        Pos2::new(r.min.x + r.width() * 0.18, r.min.y + r.height() * 0.54),
        Pos2::new(r.min.x + r.width() * 0.50, r.min.y + r.height() * 0.54),
        Pos2::new(r.min.x + r.width() * 0.42, r.max.y),
        Pos2::new(r.min.x + r.width() * 0.82, r.min.y + r.height() * 0.44),
        Pos2::new(r.min.x + r.width() * 0.50, r.min.y + r.height() * 0.44),
        Pos2::new(r.min.x + r.width() * 0.56, r.min.y),
    ];
    p.add(Shape::line(pts, st));
}

/// Pagina 6: Gaming (gamepad)
pub fn icon_gamepad(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.55_f32, color);
    let r = rect.shrink(rect.width() * 0.14);
    let body = Rect::from_min_max(
        Pos2::new(r.left(), r.top() + r.height() * 0.18),
        Pos2::new(r.right(), r.bottom() - r.height() * 0.14),
    );
    p.rect_stroke(body, Rounding::same(body.height() * 0.46), st);
    // D-pad sinistra
    let dx = body.left() + body.width() * 0.28;
    let cy = body.center().y;
    p.line_segment([Pos2::new(dx - 2.6, cy), Pos2::new(dx + 2.6, cy)], st);
    p.line_segment([Pos2::new(dx, cy - 2.6), Pos2::new(dx, cy + 2.6)], st);
    // Pulsanti destra
    let bx = body.right() - body.width() * 0.28;
    p.circle_filled(Pos2::new(bx - 2.0, cy + 1.2), 1.3, color);
    p.circle_filled(Pos2::new(bx + 2.0, cy - 1.2), 1.3, color);
}

/// Pagina 7: Sistema (chip)
pub fn icon_chip(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    let r = rect.shrink(rect.width() * 0.24);
    p.rect_stroke(r, Rounding::same(3.0), st);
    let inner = r.shrink(r.width() * 0.27);
    p.rect_stroke(inner, Rounding::same(1.2), st);
    let pin = rect.width() * 0.11;
    for f in [0.32_f32, 0.68] {
        let px = r.min.x + r.width() * f;
        let py = r.min.y + r.height() * f;
        p.line_segment([Pos2::new(px, r.min.y - pin), Pos2::new(px, r.min.y)], st);
        p.line_segment([Pos2::new(px, r.max.y), Pos2::new(px, r.max.y + pin)], st);
        p.line_segment([Pos2::new(r.min.x - pin, py), Pos2::new(r.min.x, py)], st);
        p.line_segment([Pos2::new(r.max.x, py), Pos2::new(r.max.x + pin, py)], st);
    }
}

pub fn icon_search(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.55_f32, color);
    let r = rect.shrink(rect.width() * 0.18);
    let c = Pos2::new(r.min.x + r.width() * 0.42, r.min.y + r.height() * 0.42);
    let rad = r.width() * 0.34;
    p.circle_stroke(c, rad, st);
    p.line_segment([Pos2::new(c.x + rad * 0.72, c.y + rad * 0.72), r.max], st);
}

pub fn icon_sun(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.5_f32, color);
    let c = rect.center();
    let rad = rect.width() * 0.20;
    p.circle_stroke(c, rad, st);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        let r0 = rect.width() * 0.30;
        let r1 = rect.width() * 0.40;
        p.line_segment(
            [
                Pos2::new(c.x + r0 * a.cos(), c.y + r0 * a.sin()),
                Pos2::new(c.x + r1 * a.cos(), c.y + r1 * a.sin()),
            ],
            st,
        );
    }
}

pub fn icon_moon(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.5_f32, color);
    let c = rect.center();
    let r = rect.width() * 0.31;
    let d_x = 0.38_f32 * r;
    let d_y = -0.34_f32 * r;
    let d = (d_x * d_x + d_y * d_y).sqrt();
    let r2 = 0.88_f32 * r;
    let base = d_y.atan2(d_x);
    let cos_a = ((r * r + d * d - r2 * r2) / (2.0 * r * d)).clamp(-1.0, 1.0);
    let alpha = cos_a.acos();
    let start_out = base + alpha;
    let end_out = base + std::f32::consts::TAU - alpha;
    let mut pts = Vec::with_capacity(28);
    for i in 0..=14 {
        let a = start_out + (end_out - start_out) * (i as f32 / 14.0);
        pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
    }
    let c2 = Pos2::new(c.x + d_x, c.y + d_y);
    let p_tip1 = pts[0];
    let p_tip2 = *pts.last().unwrap();
    let mut a2_start = (p_tip2.y - c2.y).atan2(p_tip2.x - c2.x);
    let mut a2_end = (p_tip1.y - c2.y).atan2(p_tip1.x - c2.x);
    while a2_end - a2_start > std::f32::consts::PI {
        a2_end -= std::f32::consts::TAU;
    }
    while a2_start - a2_end > std::f32::consts::PI {
        a2_start -= std::f32::consts::TAU;
    }
    for i in 1..=12 {
        let a = a2_start + (a2_end - a2_start) * (i as f32 / 12.0);
        pts.push(Pos2::new(c2.x + r2 * a.cos(), c2.y + r2 * a.sin()));
    }
    p.add(Shape::line(pts, st));
}

pub fn icon_arrow_up_down(p: &Painter, rect: Rect, up: bool, color: Color32) {
    let st = Stroke::new(1.5_f32, color);
    let cx = rect.center().x;
    let top = rect.top() + rect.height() * 0.2;
    let bot = rect.bottom() - rect.height() * 0.2;
    p.line_segment([Pos2::new(cx, top), Pos2::new(cx, bot)], st);
    let arm = rect.width() * 0.24;
    if up {
        p.line_segment([Pos2::new(cx - arm, top + arm), Pos2::new(cx, top)], st);
        p.line_segment([Pos2::new(cx + arm, top + arm), Pos2::new(cx, top)], st);
    } else {
        p.line_segment([Pos2::new(cx - arm, bot - arm), Pos2::new(cx, bot)], st);
        p.line_segment([Pos2::new(cx + arm, bot - arm), Pos2::new(cx, bot)], st);
    }
}

pub const SHORTCUT_ICON_NAMES: [&str; 16] = [
    "globe", "chat", "music", "video", "code", "mic", "vol", "crop",
    "lock", "pulse", "folder", "gamepad", "display", "play", "terminal", "gear",
];

pub fn draw_shortcut_icon(p: &Painter, rect: Rect, icon: &str, color: Color32) {
    let st = Stroke::new(1.55_f32, color);
    let r = rect.shrink(rect.width() * 0.18);
    let c = r.center();
    match icon {
        "chat" => {
            let b = Rect::from_min_max(r.min, Pos2::new(r.max.x, r.max.y - r.height() * 0.18));
            p.rect_stroke(b, Rounding::same(3.5), st);
            p.line_segment(
                [
                    Pos2::new(b.left() + b.width() * 0.25, b.bottom()),
                    Pos2::new(b.left() + b.width() * 0.16, r.bottom()),
                ],
                st,
            );
        }
        "music" => {
            let cy = r.bottom() - r.height() * 0.2;
            p.circle_stroke(Pos2::new(r.left() + r.width() * 0.25, cy), r.width() * 0.15, st);
            p.circle_stroke(Pos2::new(r.right() - r.width() * 0.22, cy), r.width() * 0.15, st);
            p.line_segment(
                [
                    Pos2::new(r.left() + r.width() * 0.40, cy),
                    Pos2::new(r.left() + r.width() * 0.40, r.top() + 1.0),
                ],
                st,
            );
            p.line_segment(
                [
                    Pos2::new(r.left() + r.width() * 0.40, r.top() + 1.0),
                    Pos2::new(r.right() - r.width() * 0.08, r.top() + 1.0),
                ],
                st,
            );
            p.line_segment(
                [
                    Pos2::new(r.right() - r.width() * 0.08, r.top() + 1.0),
                    Pos2::new(r.right() - r.width() * 0.08, cy),
                ],
                st,
            );
        }
        "video" | "play" => {
            if icon == "video" {
                p.rect_stroke(r, Rounding::same(3.2), st);
            }
            let s = r.width() * 0.24;
            let pts = vec![
                Pos2::new(c.x - s * 0.65, c.y - s),
                Pos2::new(c.x + s * 0.9, c.y),
                Pos2::new(c.x - s * 0.65, c.y + s),
                Pos2::new(c.x - s * 0.65, c.y - s),
            ];
            p.add(Shape::line(pts, st));
        }
        "code" => {
            p.line_segment([Pos2::new(c.x - 2.0, r.top() + 2.0), Pos2::new(r.left() + 1.0, c.y)], st);
            p.line_segment([Pos2::new(r.left() + 1.0, c.y), Pos2::new(c.x - 2.0, r.bottom() - 2.0)], st);
            p.line_segment([Pos2::new(c.x + 2.0, r.top() + 2.0), Pos2::new(r.right() - 1.0, c.y)], st);
            p.line_segment([Pos2::new(r.right() - 1.0, c.y), Pos2::new(c.x + 2.0, r.bottom() - 2.0)], st);
        }
        "mic" => {
            let cap = Rect::from_center_size(
                Pos2::new(c.x, r.top() + r.height() * 0.34),
                Vec2::new(r.width() * 0.36, r.height() * 0.52),
            );
            p.rect_stroke(cap, Rounding::same(cap.width() * 0.5), st);
            p.line_segment([Pos2::new(c.x, cap.bottom()), Pos2::new(c.x, r.bottom())], st);
            p.line_segment([Pos2::new(c.x - 4.0, r.bottom()), Pos2::new(c.x + 4.0, r.bottom())], st);
        }
        "vol" => {
            p.rect_stroke(
                Rect::from_center_size(Pos2::new(r.left() + r.width() * 0.28, c.y), Vec2::new(r.width() * 0.28, r.height() * 0.44)),
                Rounding::same(1.5),
                st,
            );
            p.line_segment([Pos2::new(r.right() - 2.5, r.top() + 3.0), Pos2::new(r.right() - 2.5, r.bottom() - 3.0)], st);
        }
        "crop" => {
            p.rect_stroke(r.shrink(1.5), Rounding::same(2.0), st);
            p.circle_stroke(c, r.width() * 0.16, st);
        }
        "lock" => {
            let body = Rect::from_min_max(Pos2::new(r.left() + 1.0, c.y - 1.0), Pos2::new(r.right() - 1.0, r.bottom()));
            p.rect_stroke(body, Rounding::same(2.5), st);
            p.circle_stroke(Pos2::new(c.x, body.top() - 2.5), r.width() * 0.22, st);
        }
        "pulse" => {
            let pts = vec![
                Pos2::new(r.left(), c.y),
                Pos2::new(r.left() + r.width() * 0.28, c.y),
                Pos2::new(r.left() + r.width() * 0.45, r.top() + 1.0),
                Pos2::new(r.left() + r.width() * 0.62, r.bottom() - 1.0),
                Pos2::new(r.left() + r.width() * 0.78, c.y),
                Pos2::new(r.right(), c.y),
            ];
            p.add(Shape::line(pts, st));
        }
        "folder" => {
            p.rect_stroke(Rect::from_min_max(Pos2::new(r.left(), r.top() + 2.5), r.max), Rounding::same(2.5), st);
            p.line_segment([Pos2::new(r.left(), r.top() + 2.5), Pos2::new(r.left() + r.width() * 0.42, r.top() + 2.5)], st);
        }
        "gamepad" => icon_gamepad(p, rect, color),
        "display" => icon_display(p, rect, color),
        "terminal" => {
            p.rect_stroke(r, Rounding::same(2.5), st);
            p.line_segment([Pos2::new(r.left() + 3.0, c.y - 2.5), Pos2::new(c.x, c.y)], st);
            p.line_segment([Pos2::new(c.x, c.y), Pos2::new(r.left() + 3.0, c.y + 2.5)], st);
            p.line_segment([Pos2::new(c.x + 1.5, c.y + 2.5), Pos2::new(r.right() - 3.0, c.y + 2.5)], st);
        }
        "gear" => {
            p.circle_stroke(c, r.width() * 0.34, st);
            p.circle_filled(c, 2.0, color);
        }
        _ => {
            // globe
            let rad = r.width() * 0.44;
            p.circle_stroke(c, rad, st);
            p.line_segment([Pos2::new(c.x - rad, c.y), Pos2::new(c.x + rad, c.y)], st);
            p.line_segment([Pos2::new(c.x, c.y - rad), Pos2::new(c.x, c.y + rad)], st);
        }
    }
}

pub fn draw_sparkline(p: &Painter, rect: Rect, values: &[f32], color: Color32) {
    if values.len() < 2 {
        return;
    }
    let min_v = values.iter().copied().fold(f32::INFINITY, f32::min);
    let max_v = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = (max_v - min_v).max(10.0);
    let lo = (min_v - span * 0.1).max(0.0);
    let hi = lo + span * 1.2;

    let n = values.len();
    let pts: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let tx = i as f32 / (n - 1) as f32;
            let ty = ((v - lo) / (hi - lo)).clamp(0.08, 0.92);
            Pos2::new(
                rect.min.x + tx * rect.width(),
                rect.max.y - ty * rect.height(),
            )
        })
        .collect();

    let [cr, cg, cb, _] = color.to_srgba_unmultiplied();
    let fill_top = Color32::from_rgba_unmultiplied(cr, cg, cb, 36);
    let fill_bot = Color32::from_rgba_unmultiplied(cr, cg, cb, 0);
    let mut mesh = eframe::egui::Mesh::default();
    for (i, pt) in pts.iter().enumerate() {
        mesh.colored_vertex(*pt, fill_top);
        mesh.colored_vertex(Pos2::new(pt.x, rect.max.y), fill_bot);
        if i > 0 {
            let base = ((i - 1) * 2) as u32;
            mesh.add_triangle(base, base + 2, base + 1);
            mesh.add_triangle(base + 2, base + 3, base + 1);
        }
    }
    p.add(Shape::mesh(mesh));
    p.add(Shape::line(pts, Stroke::new(2.0_f32, color)));
}

/// Tacche di potenza del segnale Wi-Fi (1..=4)
pub fn icon_wifi_bars(
    p: &Painter,
    rect: Rect,
    bars: u8,
    active_col: Color32,
    muted_col: Color32,
) {
    let r = rect.shrink(rect.width() * 0.12);
    let gap = 2.2_f32;
    let bar_w = ((r.width() - gap * 3.0) / 4.0).max(2.2);
    for i in 0..4u8 {
        let frac = 0.32 + (i as f32) * 0.226;
        let bh = r.height() * frac;
        let bx = r.left() + (i as f32) * (bar_w + gap);
        let br = Rect::from_min_max(
            Pos2::new(bx, r.bottom() - bh),
            Pos2::new(bx + bar_w, r.bottom()),
        );
        let col = if i < bars { active_col } else { muted_col };
        p.rect_filled(br, Rounding::same(1.3), col);
    }
}

/// Icona occhio per mostrare/nascondere password (con sbarra quando nascosta)
pub fn icon_eye(p: &Painter, rect: Rect, visible: bool, color: Color32) {
    let st = Stroke::new(1.5_f32, color);
    let r = rect.shrink(rect.width() * 0.16);
    let c = r.center();
    let rx = r.width() * 0.48;
    let ry = r.height() * 0.30;

    let mut top_arc = Vec::with_capacity(13);
    let mut bot_arc = Vec::with_capacity(13);
    for i in 0..=12 {
        let t = (i as f32 / 12.0) * std::f32::consts::PI;
        let x = c.x - rx * t.cos();
        let dy = ry * t.sin();
        top_arc.push(Pos2::new(x, c.y - dy));
        bot_arc.push(Pos2::new(x, c.y + dy));
    }
    p.add(Shape::line(top_arc, st));
    p.add(Shape::line(bot_arc, st));
    p.circle_stroke(c, r.width() * 0.14, st);

    if !visible {
        p.line_segment(
            [
                Pos2::new(r.left() + 1.5, r.bottom() - 1.5),
                Pos2::new(r.right() - 1.5, r.top() + 1.5),
            ],
            st,
        );
    }
}

/// Cerchio con segno di spunta vettoriale (passi completati / riepilogo finale)
pub fn icon_check_circle(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.7_f32, color);
    let r = rect.shrink(rect.width() * 0.12);
    let c = r.center();
    let rad = r.width().min(r.height()) * 0.46;
    p.circle_stroke(c, rad, st);
    let pts = vec![
        Pos2::new(c.x - rad * 0.42, c.y + rad * 0.02),
        Pos2::new(c.x - rad * 0.10, c.y + rad * 0.34),
        Pos2::new(c.x + rad * 0.46, c.y - rad * 0.28),
    ];
    p.add(Shape::line(pts, st));
}

/// Illustrazione minimale della board STM32MP157F-DK2 con la porta USB-C CN7 evidenziata
pub fn draw_cn7_board_diagram(
    p: &Painter,
    rect: Rect,
    dark: bool,
    accent: Color32,
    ok_col: Color32,
    ink: Color32,
    sub: Color32,
    usb_found: bool,
) {
    let bg = if dark {
        Color32::from_rgba_unmultiplied(11, 22, 38, 210)
    } else {
        Color32::from_rgba_unmultiplied(234, 244, 253, 225)
    };
    let border_col = if dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 26)
    } else {
        Color32::from_rgba_unmultiplied(14, 34, 54, 28)
    };
    p.rect(rect, Rounding::same(18.0), bg, Stroke::new(1.0_f32, border_col));

    // Sagoma scheda STM32MP157F-DK2
    let bw = rect.width() * 0.62;
    let bh = rect.height() * 0.62;
    let board_r = Rect::from_min_size(
        Pos2::new(rect.left() + rect.width() * 0.08, rect.center().y - bh * 0.5),
        Vec2::new(bw, bh),
    );
    let pcb_fill = if dark {
        Color32::from_rgb(0x14, 0x26, 0x3E)
    } else {
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    };
    p.rect(
        board_r,
        Rounding::same(12.0),
        pcb_fill,
        Stroke::new(1.5_f32, sub),
    );

    // Display 4" interno
    let scr_r = board_r.shrink2(Vec2::new(bw * 0.10, bh * 0.14));
    let scr_fill = if dark {
        Color32::from_rgb(0x0B, 0x16, 0x26)
    } else {
        Color32::from_rgb(0xE7, 0xF1, 0xFB)
    };
    p.rect(
        scr_r,
        Rounding::same(7.0),
        scr_fill,
        Stroke::new(1.0_f32, border_col),
    );

    // Porta CN6 (alimentazione, in basso a sinistra, discreta)
    let cn6_r = Rect::from_center_size(
        Pos2::new(board_r.left(), board_r.bottom() - bh * 0.24),
        Vec2::new(8.0, 16.0),
    );
    p.rect_filled(cn6_r, Rounding::same(3.0), sub);

    // Porta CN7 USB-C OTG (lato destro, evidenziata con alone)
    let highlight = if usb_found { ok_col } else { accent };
    let [hr, hg, hb, _] = highlight.to_srgba_unmultiplied();
    let cn7_c = Pos2::new(board_r.right(), board_r.center().y);
    p.circle_filled(cn7_c, 16.0, Color32::from_rgba_unmultiplied(hr, hg, hb, 42));
    let cn7_r = Rect::from_center_size(cn7_c, Vec2::new(10.0, 20.0));
    p.rect_filled(cn7_r, Rounding::same(4.0), highlight);

    // Cavo USB-C da CN7 verso l'icona del PC a destra
    let pc_r = Rect::from_center_size(
        Pos2::new(rect.right() - rect.width() * 0.13, rect.center().y),
        Vec2::new(34.0, 26.0),
    );
    p.line_segment(
        [Pos2::new(cn7_r.right() + 2.0, cn7_c.y), Pos2::new(pc_r.left() - 3.0, pc_r.center().y)],
        Stroke::new(2.2_f32, highlight),
    );
    icon_display(p, pc_r, ink);

    // Etichetta "CN7 USB-C"
    let lbl_galley = p.layout_no_wrap(
        "CN7 USB-C".to_owned(),
        crate::ui::theme::font_reg(11.0),
        highlight,
    );
    p.galley(
        Pos2::new(cn7_c.x - lbl_galley.size().x * 0.45, cn7_c.y - 29.0),
        lbl_galley,
        highlight,
    );
}
