use eframe::egui::{Color32, Painter, Pos2, Rect, Rounding, Shape, Stroke, Vec2};

/// Marchio geometrico minimale "Desk Panel" (doppia capsula inclinata + punti luce)
pub fn draw_brand_mark(p: &Painter, rect: Rect, primary: Color32, secondary: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.42;
    let w = (s * 0.34).max(3.0);

    p.line_segment(
        [
            Pos2::new(c.x - s * 0.62, c.y + s * 0.52),
            Pos2::new(c.x - s * 0.04, c.y - s * 0.52),
        ],
        Stroke::new(w, primary),
    );
    p.line_segment(
        [
            Pos2::new(c.x + s * 0.04, c.y + s * 0.52),
            Pos2::new(c.x + s * 0.54, c.y - s * 0.30),
        ],
        Stroke::new(w, secondary),
    );
    p.circle_filled(Pos2::new(c.x - s * 0.66, c.y - s * 0.44), w * 0.50, secondary);
    p.circle_filled(Pos2::new(c.x + s * 0.66, c.y - s * 0.56), w * 0.50, primary);
}

/// Icona 0: Griglia Bento 2x2 arrotondata (Rete & Panoramica)
pub fn icon_grid(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.65_f32, color);
    let r = rect.shrink(rect.width() * 0.16);
    let gap = r.width() * 0.18;
    let cell = (r.width() - gap) * 0.5;
    for row in 0..2 {
        for col in 0..2 {
            let min = Pos2::new(
                r.min.x + col as f32 * (cell + gap),
                r.min.y + row as f32 * (cell + gap),
            );
            let sub = Rect::from_min_size(min, Vec2::splat(cell));
            p.rect_stroke(sub, Rounding::same(2.4), st);
        }
    }
}

/// Icona 1: Gocce / Palette cromatica (Stile & Accenti)
pub fn icon_palette(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.65_f32, color);
    let r = rect.shrink(rect.width() * 0.15);
    let rad = r.width() * 0.29;
    let c1 = Pos2::new(r.center().x, r.min.y + rad + 0.5);
    let c2 = Pos2::new(r.min.x + rad + 0.5, r.max.y - rad - 0.5);
    let c3 = Pos2::new(r.max.x - rad - 0.5, r.max.y - rad - 0.5);
    p.circle_stroke(c1, rad, st);
    p.circle_stroke(c2, rad, st);
    p.circle_stroke(c3, rad, st);
}

/// Icona 2: Schermo 16:10 + regolazione luce (Display MIPI-DSI)
pub fn icon_display(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.65_f32, color);
    let r = rect.shrink(rect.width() * 0.14);
    let scr = Rect::from_min_max(
        r.min,
        Pos2::new(r.max.x, r.max.y - r.height() * 0.24),
    );
    p.rect_stroke(scr, Rounding::same(3.2), st);
    let stand_y = r.max.y - 0.5;
    p.line_segment(
        [
            Pos2::new(r.center().x, scr.max.y),
            Pos2::new(r.center().x, stand_y),
        ],
        st,
    );
    p.line_segment(
        [
            Pos2::new(r.center().x - r.width() * 0.26, stand_y),
            Pos2::new(r.center().x + r.width() * 0.26, stand_y),
        ],
        st,
    );
}

/// Icona 3: Sole + Nuvola minimale (Meteo)
pub fn icon_weather(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.65_f32, color);
    let r = rect.shrink(rect.width() * 0.15);
    let sun_c = Pos2::new(r.min.x + r.width() * 0.34, r.min.y + r.height() * 0.34);
    p.circle_stroke(sun_c, r.width() * 0.20, st);

    let cloud_rect = Rect::from_min_max(
        Pos2::new(r.min.x + r.width() * 0.16, r.min.y + r.height() * 0.48),
        Pos2::new(r.max.x, r.max.y - r.height() * 0.08),
    );
    p.rect_stroke(cloud_rect, Rounding::same(cloud_rect.height() * 0.48), st);
}

/// Icona 4: Fulmine geometrico (Azioni / Shortcuts)
pub fn icon_bolt(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.65_f32, color);
    let r = rect.shrink(rect.width() * 0.16);
    let pts = [
        Pos2::new(r.min.x + r.width() * 0.56, r.min.y),
        Pos2::new(r.min.x + r.width() * 0.18, r.min.y + r.height() * 0.54),
        Pos2::new(r.min.x + r.width() * 0.50, r.min.y + r.height() * 0.54),
        Pos2::new(r.min.x + r.width() * 0.42, r.max.y),
        Pos2::new(r.min.x + r.width() * 0.82, r.min.y + r.height() * 0.44),
        Pos2::new(r.min.x + r.width() * 0.50, r.min.y + r.height() * 0.44),
        Pos2::new(r.min.x + r.width() * 0.56, r.min.y),
    ];
    p.add(Shape::line(pts.to_vec(), st));
}

/// Icona 5: Chip / Sistema
pub fn icon_chip(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.65_f32, color);
    let r = rect.shrink(rect.width() * 0.24);
    p.rect_stroke(r, Rounding::same(3.0), st);
    let inner = r.shrink(r.width() * 0.27);
    p.rect_stroke(inner, Rounding::same(1.2), st);

    let pin_len = rect.width() * 0.11;
    for frac in [0.32_f32, 0.68] {
        let px = r.min.x + r.width() * frac;
        let py = r.min.y + r.height() * frac;
        p.line_segment([Pos2::new(px, r.min.y - pin_len), Pos2::new(px, r.min.y)], st);
        p.line_segment([Pos2::new(px, r.max.y), Pos2::new(px, r.max.y + pin_len)], st);
        p.line_segment([Pos2::new(r.min.x - pin_len, py), Pos2::new(r.min.x, py)], st);
        p.line_segment([Pos2::new(r.max.x, py), Pos2::new(r.max.x + pin_len, py)], st);
    }
}

/// Icona Lente di ricerca
pub fn icon_search(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    let r = rect.shrink(rect.width() * 0.18);
    let c = Pos2::new(r.min.x + r.width() * 0.42, r.min.y + r.height() * 0.42);
    let rad = r.width() * 0.34;
    p.circle_stroke(c, rad, st);
    let start = Pos2::new(c.x + rad * 0.72, c.y + rad * 0.72);
    p.line_segment([start, r.max], st);
}

/// Icona Onde Wi-Fi
pub fn icon_wifi(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    let r = rect.shrink(rect.width() * 0.18);
    let base = Pos2::new(r.center().x, r.max.y - 2.0);
    p.circle_filled(base, 1.8, color);
    for rad in [r.width() * 0.32, r.width() * 0.58] {
        let mut pts = Vec::with_capacity(13);
        for i in 0..=12 {
            let a = std::f32::consts::PI * (1.22 + 0.56 * (i as f32 / 12.0));
            pts.push(Pos2::new(base.x + rad * a.cos(), base.y + rad * a.sin()));
        }
        p.add(Shape::line(pts, st));
    }
}

/// Sparkline morbida con riempimento traslucido sottostante (stile Apple Stocks / Liquid Glass)
pub fn draw_sparkline(p: &Painter, rect: Rect, values: &[f32], color: Color32) {
    if values.len() < 2 {
        return;
    }
    let min_v = values.iter().copied().fold(0.0_f32, f32::min);
    let max_v = values.iter().copied().fold(100.0_f32, f32::max).max(min_v + 1.0);
    let n = values.len();
    let pts: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let tx = i as f32 / (n - 1) as f32;
            let ty = ((v - min_v) / (max_v - min_v)).clamp(0.08, 0.92);
            Pos2::new(
                rect.min.x + tx * rect.width(),
                rect.max.y - ty * rect.height(),
            )
        })
        .collect();

    // Lavaggio verticale morbido sotto la curva
    let [cr, cg, cb, _] = color.to_srgba_unmultiplied();
    let fill_top = Color32::from_rgba_unmultiplied(cr, cg, cb, 34);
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
