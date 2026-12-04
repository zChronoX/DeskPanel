#!/usr/bin/env python3
"""
Genera gli asset C per Desk Panel MP157:
1. Font (Light 300, Regular 400, Medium 500) subsettati e con cifre tabulari
   ('tnum': '0'..'9' rimappati sui glifi tabulari zero.tf..nine.tf) per TinyTTF.
   I font sorgente stanno nel repository, in assets/fonts/ (mai in cartelle temporanee).
2. Icone minimaliste in formato LVGL v9 LV_COLOR_FORMAT_A8 (8x supersampling Lanczos).

Uso (dalla radice del repository o da qualsiasi cartella):
    python firmware/tools/gen_assets.py
Richiede: pip install fonttools pillow
"""
import io
import math
import pathlib

from fontTools import subset
from fontTools.ttLib import TTFont
from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parent.parent  # cartella firmware/
REPO_ROOT = ROOT.parent
ASSETS_DIR = ROOT / "src" / "assets"
FONT_DIR = REPO_ROOT / "assets" / "fonts"

# Font della board: file statici nel repository (pesi 300 / 400 / 500)
FONT_FILES = {
    "light": FONT_DIR / "Inter" / "Inter-Light.ttf",
    "regular": FONT_DIR / "Inter" / "Inter-Regular.ttf",
    "medium": FONT_DIR / "Inter" / "Inter-Medium.ttf",
}

KEEP_CHARS = (
    "".join(chr(c) for c in range(0x20, 0x7F))
    + "".join(chr(c) for c in range(0xA0, 0x100))
    + "‘’‚“”„•–—…‹›€™↑↓←→"
)

DIGIT_MAP = {
    0x30: "zero.tf",
    0x31: "one.tf",
    0x32: "two.tf",
    0x33: "three.tf",
    0x34: "four.tf",
    0x35: "five.tf",
    0x36: "six.tf",
    0x37: "seven.tf",
    0x38: "eight.tf",
    0x39: "nine.tf",
}


def build_tnum_subset_ttf(path: pathlib.Path) -> bytes:
    if not path.is_file():
        raise SystemExit(f"[font] File mancante: {path} (i font sorgente vanno in assets/fonts/)")
    member = path.name
    # recalcTimestamp=False: stessa data del file sorgente, cosi' i file generati non cambiano a ogni esecuzione
    tt = TTFont(str(path), recalcTimestamp=False)
    glyph_set = set(tt.getGlyphOrder())

    # Rimappa '0'..'9' sui glifi tabulari (.tf) prima del subsetting
    mapped = 0
    for table in tt["cmap"].tables:
        if table.isUnicode():
            for codepoint, tf_name in DIGIT_MAP.items():
                if tf_name in glyph_set and codepoint in table.cmap:
                    table.cmap[codepoint] = tf_name
                    mapped += 1

    # Verifica che tutte le cifre abbiano la stessa larghezza di avanzamento
    cmap = tt.getBestCmap()
    hmtx = tt["hmtx"].metrics
    widths = {chr(cp): hmtx[cmap[cp]][0] for cp in range(0x30, 0x3A)}
    assert len(set(widths.values())) == 1, f"Larghezze cifre non tabulari in {member}: {widths}"
    print(f"[font] {member}: cifre tnum verificate (advance={next(iter(widths.values()))})")

    options = subset.Options()
    options.layout_features = []
    options.name_IDs = [1, 2, 4, 6]
    options.hinting = False
    options.desubroutinize = True

    subsetter = subset.Subsetter(options=options)
    subsetter.populate(text=KEEP_CHARS)
    subsetter.subset(tt)

    out = io.BytesIO()
    tt.save(out)
    return out.getvalue()


def format_c_array(name: str, data: bytes) -> str:
    lines = [f"const uint8_t {name}[{len(data)}] = {{"]
    for i in range(0, len(data), 16):
        chunk = ", ".join(f"0x{b:02x}" for b in data[i : i + 16])
        lines.append(f"    {chunk},")
    lines.append("};")
    lines.append(f"const size_t {name}_size = {len(data)};\n")
    return "\n".join(lines)


def generate_fonts():
    ASSETS_DIR.mkdir(parents=True, exist_ok=True)
    light = build_tnum_subset_ttf(FONT_FILES["light"])
    regular = build_tnum_subset_ttf(FONT_FILES["regular"])
    medium = build_tnum_subset_ttf(FONT_FILES["medium"])

    h_text = """#ifndef INTER_FONTS_DATA_H
#define INTER_FONTS_DATA_H

#include <stddef.h>
#include <stdint.h>

extern const uint8_t inter_light_ttf[];
extern const size_t inter_light_ttf_size;

extern const uint8_t inter_regular_ttf[];
extern const size_t inter_regular_ttf_size;

extern const uint8_t inter_medium_ttf[];
extern const size_t inter_medium_ttf_size;

#endif /* INTER_FONTS_DATA_H */
"""
    c_text = (
        '#include "inter_fonts_data.h"\n\n'
        + format_c_array("inter_light_ttf", light)
        + "\n"
        + format_c_array("inter_regular_ttf", regular)
        + "\n"
        + format_c_array("inter_medium_ttf", medium)
    )
    (ASSETS_DIR / "inter_fonts_data.h").write_text(h_text, encoding="utf-8")
    (ASSETS_DIR / "inter_fonts_data.c").write_text(c_text, encoding="utf-8")
    print(
        f"[font] Scritti inter_fonts_data.c/h "
        f"(light={len(light)} B, regular={len(regular)} B, medium={len(medium)} B)"
    )


# ------------------------------------------------------------------ ICONE A8
SCALE = 8


def make_canvas(size: int):
    img = Image.new("L", (size * SCALE, size * SCALE), 0)
    draw = ImageDraw.Draw(img)
    return img, draw


def s(val: float) -> float:
    return val * SCALE


def stroke_line(draw: ImageDraw.ImageDraw, p1, p2, w: float, color=255):
    sw = int(round(s(w)))
    x1, y1 = s(p1[0]), s(p1[1])
    x2, y2 = s(p2[0]), s(p2[1])
    draw.line([(x1, y1), (x2, y2)], fill=color, width=sw)
    r = sw / 2.0
    for cx, cy in ((x1, y1), (x2, y2)):
        draw.ellipse([cx - r, cy - r, cx + r, cy + r], fill=color)


def stroke_polyline(draw: ImageDraw.ImageDraw, pts, w: float, closed=False, color=255):
    count = len(pts) if closed else len(pts) - 1
    for i in range(count):
        stroke_line(draw, pts[i], pts[(i + 1) % len(pts)], w, color=color)


def stroke_arc(draw: ImageDraw.ImageDraw, box, start_deg, end_deg, w: float, color=255):
    x0, y0, x1, y1 = [s(v) for v in box]
    sw = int(round(s(w)))
    draw.arc([x0, y0, x1, y1], start=start_deg, end=end_deg, fill=color, width=sw)


def stroke_roundrect(draw: ImageDraw.ImageDraw, box, radius: float, w: float, color=255):
    x0, y0, x1, y1 = [s(v) for v in box]
    draw.rounded_rectangle([x0, y0, x1, y1], radius=s(radius), outline=color, width=int(round(s(w))))


def finalize(img: Image.Image, size: int) -> bytes:
    out = img.resize((size, size), Image.Resampling.LANCZOS)
    return out.tobytes()


def icon_dock_home():
    sz, w = 24, 1.85
    img, d = make_canvas(sz)
    # Tetto spiovente morbido + pareti arrotondate
    stroke_polyline(d, [(3.5, 11.0), (12.0, 3.8), (20.5, 11.0)], w)
    stroke_polyline(d, [(6.0, 9.8), (6.0, 19.5), (18.0, 19.5), (18.0, 9.8)], w)
    stroke_line(d, (10.2, 19.5), (10.2, 14.5), w)
    stroke_line(d, (13.8, 19.5), (13.8, 14.5), w)
    stroke_line(d, (10.2, 14.5), (13.8, 14.5), w)
    return sz, finalize(img, sz)


def icon_dock_music():
    sz, w = 24, 1.85
    img, d = make_canvas(sz)
    stroke_line(d, (9.0, 17.5), (9.0, 6.2), w)
    stroke_line(d, (18.5, 15.8), (18.5, 4.5), w)
    stroke_line(d, (9.0, 6.2), (18.5, 4.5), w)
    stroke_line(d, (9.0, 9.5), (18.5, 7.8), w)
    d.ellipse([s(4.2), s(15.2), s(9.8), s(20.2)], outline=255, width=int(round(s(w))))
    d.ellipse([s(13.7), s(13.5), s(19.3), s(18.5)], outline=255, width=int(round(s(w))))
    return sz, finalize(img, sz)


def icon_dock_weather():
    sz, w = 24, 1.85
    img, d = make_canvas(sz)
    # Sole parziale in alto a sinistra + nuvola pulita in primo piano
    stroke_arc(d, (4.2, 4.2, 12.6, 12.6), 160, 355, w)
    stroke_line(d, (8.4, 1.8), (8.4, 2.8), w)
    stroke_line(d, (2.0, 8.4), (3.0, 8.4), w)
    stroke_line(d, (3.8, 3.8), (4.6, 4.6), w)
    # Nuvola
    stroke_arc(d, (8.0, 8.8, 17.5, 18.0), 185, 355, w)
    stroke_arc(d, (14.2, 11.2, 21.0, 18.5), 250, 90, w)
    stroke_arc(d, (4.2, 11.8, 10.8, 18.5), 90, 275, w)
    stroke_line(d, (7.4, 18.5), (17.8, 18.5), w)
    return sz, finalize(img, sz)


def icon_dock_shortcuts():
    sz, w = 24, 1.8
    img, d = make_canvas(sz)
    stroke_roundrect(d, (3.8, 3.8, 10.6, 10.6), 2.2, w)
    stroke_roundrect(d, (13.4, 3.8, 20.2, 10.6), 2.2, w)
    stroke_roundrect(d, (3.8, 13.4, 10.6, 20.2), 2.2, w)
    stroke_roundrect(d, (13.4, 13.4, 20.2, 20.2), 2.2, w)
    return sz, finalize(img, sz)


def icon_dock_audio():
    sz, w = 24, 1.85
    img, d = make_canvas(sz)
    # 3 fader verticali con pomello circolare
    for x, ky in ((6.0, 9.0), (12.0, 15.0), (18.0, 7.5)):
        stroke_line(d, (x, 4.0), (x, ky - 2.6), w)
        stroke_line(d, (x, ky + 2.6), (x, 20.0), w)
        d.ellipse(
            [s(x - 2.4), s(ky - 2.4), s(x + 2.4), s(ky + 2.4)],
            outline=255,
            width=int(round(s(w))),
        )
    return sz, finalize(img, sz)


def icon_dock_clock():
    sz, w = 24, 1.85
    img, d = make_canvas(sz)
    d.ellipse([s(3.5), s(3.5), s(20.5), s(20.5)], outline=255, width=int(round(s(w))))
    stroke_line(d, (12.0, 7.2), (12.0, 12.2), w)
    stroke_line(d, (12.0, 12.2), (15.6, 14.4), w)
    return sz, finalize(img, sz)


def icon_media_prev():
    sz, w = 18, 1.7
    img, d = make_canvas(sz)
    stroke_line(d, (4.5, 4.5), (4.5, 13.5), w)
    d.polygon([(s(6.8), s(9.0)), (s(13.6), s(4.6)), (s(13.6), s(13.4))], fill=255)
    return sz, finalize(img, sz)


def icon_media_next():
    sz, w = 18, 1.7
    img, d = make_canvas(sz)
    stroke_line(d, (13.5, 4.5), (13.5, 13.5), w)
    d.polygon([(s(11.2), s(9.0)), (s(4.4), s(4.6)), (s(4.4), s(13.4))], fill=255)
    return sz, finalize(img, sz)


def icon_media_play():
    sz = 18
    img, d = make_canvas(sz)
    d.polygon([(s(5.5), s(3.8)), (s(14.2), s(9.0)), (s(5.5), s(14.2))], fill=255)
    return sz, finalize(img, sz)


def icon_media_pause():
    sz = 18
    img, d = make_canvas(sz)
    d.rounded_rectangle([s(4.8), s(4.0), s(7.8), s(14.0)], radius=s(1.2), fill=255)
    d.rounded_rectangle([s(10.2), s(4.0), s(13.2), s(14.0)], radius=s(1.2), fill=255)
    return sz, finalize(img, sz)


def icon_theme_sun():
    sz, w = 18, 1.6
    img, d = make_canvas(sz)
    d.ellipse([s(5.6), s(5.6), s(12.4), s(12.4)], outline=255, width=int(round(s(w))))
    for deg in range(0, 360, 45):
        rad = math.radians(deg)
        p1 = (9.0 + math.cos(rad) * 5.0, 9.0 + math.sin(rad) * 5.0)
        p2 = (9.0 + math.cos(rad) * 6.8, 9.0 + math.sin(rad) * 6.8)
        stroke_line(d, p1, p2, w)
    return sz, finalize(img, sz)


def icon_theme_moon():
    sz = 18
    img, d = make_canvas(sz)
    d.ellipse([s(3.6), s(3.6), s(14.4), s(14.4)], fill=255)
    d.ellipse([s(6.8), s(2.2), s(16.4), s(11.8)], fill=0)
    return sz, finalize(img, sz)


def icon_settings_gear():
    sz, w = 20, 1.65
    img, d = make_canvas(sz)
    # Anello esterno dell'ingranaggio + 8 denti corti arrotondati + foro centrale
    for deg in range(0, 360, 45):
        rad = math.radians(deg)
        p1 = (10.0 + math.cos(rad) * 5.6, 10.0 + math.sin(rad) * 5.6)
        p2 = (10.0 + math.cos(rad) * 7.8, 10.0 + math.sin(rad) * 7.8)
        stroke_line(d, p1, p2, 2.2)
    d.ellipse([s(4.2), s(4.2), s(15.8), s(15.8)], fill=255)
    d.ellipse([s(6.6), s(6.6), s(13.4), s(13.4)], fill=0)
    return sz, finalize(img, sz)


def icon_vol_high():
    sz, w = 18, 1.65
    img, d = make_canvas(sz)
    d.polygon([(s(2.8), s(6.8)), (s(6.0), s(6.8)), (s(9.8), s(3.6)), (s(9.8), s(14.4)), (s(6.0), s(11.2)), (s(2.8), s(11.2))], fill=255)
    stroke_arc(d, (8.2, 5.2, 13.4, 12.8), 300, 60, w)
    stroke_arc(d, (6.5, 3.0, 16.0, 15.0), 305, 55, w)
    return sz, finalize(img, sz)


def icon_vol_mute():
    sz, w = 18, 1.65
    img, d = make_canvas(sz)
    d.polygon([(s(2.8), s(6.8)), (s(6.0), s(6.8)), (s(9.8), s(3.6)), (s(9.8), s(14.4)), (s(6.0), s(11.2)), (s(2.8), s(11.2))], fill=255)
    stroke_line(d, (12.0, 6.5), (16.0, 11.5), w)
    stroke_line(d, (16.0, 6.5), (12.0, 11.5), w)
    return sz, finalize(img, sz)


def generate_icons():
    icons = [
        ("ic_dock_home", icon_dock_home()),
        ("ic_dock_music", icon_dock_music()),
        ("ic_dock_weather", icon_dock_weather()),
        ("ic_dock_shortcuts", icon_dock_shortcuts()),
        ("ic_dock_audio", icon_dock_audio()),
        ("ic_dock_clock", icon_dock_clock()),
        ("ic_media_prev", icon_media_prev()),
        ("ic_media_play", icon_media_play()),
        ("ic_media_pause", icon_media_pause()),
        ("ic_media_next", icon_media_next()),
        ("ic_theme_sun", icon_theme_sun()),
        ("ic_theme_moon", icon_theme_moon()),
        ("ic_settings_gear", icon_settings_gear()),
        ("ic_vol_high", icon_vol_high()),
        ("ic_vol_mute", icon_vol_mute()),
    ]

    h_lines = [
        "#ifndef ICONS_DATA_H",
        "#define ICONS_DATA_H",
        "",
        '#include "lvgl.h"',
        "",
    ]
    c_lines = [
        '#include "icons_data.h"',
        "",
    ]

    for name, (sz, raw) in icons:
        h_lines.append(f"extern const lv_image_dsc_t {name};")
        c_lines.append(f"static const uint8_t {name}_map[{len(raw)}] = {{")
        for i in range(0, len(raw), 16):
            chunk = ", ".join(f"0x{b:02x}" for b in raw[i : i + 16])
            c_lines.append(f"    {chunk},")
        c_lines.append("};")
        c_lines.append(f"const lv_image_dsc_t {name} = {{")
        c_lines.append("    .header = {")
        c_lines.append("        .magic = LV_IMAGE_HEADER_MAGIC,")
        c_lines.append("        .cf = LV_COLOR_FORMAT_A8,")
        c_lines.append("        .flags = 0,")
        c_lines.append(f"        .w = {sz},")
        c_lines.append(f"        .h = {sz},")
        c_lines.append(f"        .stride = {sz},")
        c_lines.append("    },")
        c_lines.append(f"    .data_size = {len(raw)},")
        c_lines.append(f"    .data = {name}_map,")
        c_lines.append("};\n")

    h_lines.append("\n#endif /* ICONS_DATA_H */\n")
    (ASSETS_DIR / "icons_data.h").write_text("\n".join(h_lines), encoding="utf-8")
    (ASSETS_DIR / "icons_data.c").write_text("\n".join(c_lines), encoding="utf-8")
    print(f"[icons] Generate {len(icons)} icone A8 in icons_data.c/h")


if __name__ == "__main__":
    generate_fonts()
    generate_icons()
