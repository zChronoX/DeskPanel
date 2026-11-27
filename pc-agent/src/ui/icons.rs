use eframe::egui::{Color32, Painter, Pos2, Rect, Rounding, Shape, Stroke, Vec2};

/// Disegna il marchio geometrico "Desk Panel" (doppia capsula inclinata + punto luminoso, ispirato al design Liquid Glass)
pub fn draw_brand_mark(p: &Painter, rect: Rect, primary: Color32, secondary: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.44;
    let w = (s * 0.34).max(3.2);

    p.line_segment(
        [Pos2::new(c.x - s * 0.65, c.y + s * 0.55), Pos2::new(c.x - s * 0.05, c.y - s * 0.55)],
        Stroke::new(w, primary),
    );
    p.line_segment(
        [Pos2::new(c.x + s * 0.02, c.y + s * 0.55), Pos2::new(c.x + s * 0.52, c.y - s * 0.32)],
        Stroke::new(w, secondary),
    );
    p.circle_filled(Pos2::new(c.x - s * 0.68, c.y - s * 0.45), w * 0.52, secondary);
    p.circle_filled(Pos2::new(c.x + s * 0.68, c.y - s * 0.58), w * 0.52, primary);
}

/// Icona 0: Griglia Bento 2x2 arrotondata (Panoramica & Rete)
pub fn icon_grid(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.5_f32, color);
    let r = rect.shrink(rect.width() * 0.16);
    let gap = r.width() * 0.16;
    let cell = (r.width() - gap) * 0.5;
    for row in 0..2 {
        for col in 0..2 {
            let min = Pos2::new(
                r.min.x + col as f32 * (cell + gap),
                r.min.y + row as f32 * (cell + gap),
            );
            let sub = Rect::from_min_size(min, Vec2::splat(cell));
            p.rect_stroke(sub, Rounding::same(2.2), st);
        }
    }
}

/// Icona 1: Sliders / Display (Display & Aspetto)
pub fn icon_sliders(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.5_f32, color);
    let r = rect.shrink(rect.width() * 0.16);
    let ys = [r.min.y + r.height() * 0.22, r.center().y, r.max.y - r.height() * 0.22];
    let knobs = [0.68_f32, 0.32, 0.58];
    for (y, kx) in ys.iter().zip(knobs.iter()) {
        let cx = r.min.x + r.width() * kx;
        p.line_segment([Pos2::new(r.min.x, *y), Pos2::new(cx - 3.0, *y)], st);
        p.line_segment([Pos2::new(cx + 3.0, *y), Pos2::new(r.max.x, *y)], st);
        p.circle_stroke(Pos2::new(cx, *y), 2.5, st);
    }
}

/// Icona 2: Sole + Nuvola minimale (Città & Meteo)
pub fn icon_weather(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.5_f32, color);
    let r = rect.shrink(rect.width() * 0.16);
    let sun_c = Pos2::new(r.min.x + r.width() * 0.34, r.min.y + r.height() * 0.34);
    p.circle_stroke(sun_c, r.width() * 0.20, st);

    let cloud_rect = Rect::from_min_max(
        Pos2::new(r.min.x + r.width() * 0.16, r.min.y + r.height() * 0.48),
        Pos2::new(r.max.x, r.max.y - r.height() * 0.08),
    );
    p.rect_stroke(cloud_rect, Rounding::same(cloud_rect.height() * 0.48), st);
}

/// Icona 3: Fulmine / Azione rapida (Shortcuts)
pub fn icon_bolt(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.55_f32, color);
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

/// Icona 4: Chip CPU / Sistema (Sistema & Sensori)
pub fn icon_chip(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.5_f32, color);
    let r = rect.shrink(rect.width() * 0.24);
    p.rect_stroke(r, Rounding::same(3.0), st);
    let inner = r.shrink(r.width() * 0.26);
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
    let st = Stroke::new(1.55_f32, color);
    let r = rect.shrink(rect.width() * 0.18);
    let c = Pos2::new(r.min.x + r.width() * 0.42, r.min.y + r.height() * 0.42);
    let rad = r.width() * 0.34;
    p.circle_stroke(c, rad, st);
    let start = Pos2::new(c.x + rad * 0.72, c.y + rad * 0.72);
    p.line_segment([start, r.max], st);
}

/// Icona Radar / Discovery Wi-Fi
pub fn icon_wifi(p: &Painter, rect: Rect, color: Color32) {
    let st = Stroke::new(1.55_f32, color);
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

/// Icona Play triangolare pulita
pub fn icon_play(p: &Painter, rect: Rect, color: Color32) {
    let r = rect.shrink(rect.width() * 0.26);
    let pts = vec![
        Pos2::new(r.min.x + 1.0, r.min.y),
        Pos2::new(r.max.x, r.center().y),
        Pos2::new(r.min.x + 1.0, r.max.y),
    ];
    p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

/// Mini sparkline morbida per le card KPI in alto (stile riferimento Liquid Glass)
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
            let ty = ((v - min_v) / (max_v - min_v)).clamp(0.05, 0.95);
            Pos2::new(
                rect.min.x + tx * rect.width(),
                rect.max.y - ty * rect.height(),
            )
        })
        .collect();

    p.add(Shape::line(pts, Stroke::new(2.0_f32, color)));
}
