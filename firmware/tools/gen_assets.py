#!/usr/bin/env python3
"""
Genera gli asset C per Desk Panel MP157:
1. Font Google Sans Flex (Light 300, Regular 400, Medium 500) subsettati e con cifre tabulari
   ('tnum': '0'..'9' rimappati sui glifi tabulari zero.tf..nine.tf) per TinyTTF.
   I font sorgente stanno nel repository, in assets/fonts/GoogleSansFlex/ (mai in cartelle temporanee).
2. Icone minimaliste in formato LVGL v9 LV_COLOR_FORMAT_A8 (8x supersampling Lanczos):
   dock, media, audio, tema, impostazioni, 17 icone shortcut e icone meteo (22px e 40px).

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
FONT_DIR = REPO_ROOT / "assets" / "fonts" / "GoogleSansFlex"

# Font della board: istanze statiche nel repository (pesi 300 / 400 / 500)
FONT_FILES = {
    "light": FONT_DIR / "GoogleSansFlex-Light.ttf",
    "regular": FONT_DIR / "GoogleSansFlex-Regular.ttf",
    "medium": FONT_DIR / "GoogleSansFlex-Medium.ttf",
}

KEEP_CHARS = (
    "".join(chr(c) for c in range(0x20, 0x7F))
    + "".join(chr(c) for c in range(0xA0, 0x100))
    + "‘’‚“”„•–—−…‹›€™↑↓←→"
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
        raise SystemExit(f"[font] File mancante: {path} (i font sorgente vanno in assets/fonts/GoogleSansFlex/)")
    member = path.name
    # recalcTimestamp=False: stessa data del file sorgente, cosi' i file generati non cambiano a ogni esecuzione
    tt = TTFont(str(path), recalcTimestamp=False)
    glyph_set = set(tt.getGlyphOrder())

    # Rimappa '0'..'9' sui glifi tabulari (.tf) prima del subsetting
    for table in tt["cmap"].tables:
        if table.isUnicode():
            for codepoint, tf_name in DIGIT_MAP.items():
                if tf_name in glyph_set and codepoint in table.cmap:
                    table.cmap[codepoint] = tf_name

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
        f"[font] Scritti inter_fonts_data.c/h (Google Sans Flex) "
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


def stroke_circle(draw: ImageDraw.ImageDraw, cx: float, cy: float, r: float, w: float, color=255):
    draw.ellipse([s(cx - r), s(cy - r), s(cx + r), s(cy + r)], outline=color, width=int(round(s(w))))


def finalize(img: Image.Image, size: int) -> bytes:
    out = img.resize((size, size), Image.Resampling.LANCZOS)
    return out.tobytes()


# ---------------- Dock & Controlli Base ----------------

def icon_dock_home():
    sz, w = 24, 1.85
    img, d = make_canvas(sz)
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
    stroke_arc(d, (4.2, 4.2, 12.6, 12.6), 160, 355, w)
    stroke_line(d, (8.4, 1.8), (8.4, 2.8), w)
    stroke_line(d, (2.0, 8.4), (3.0, 8.4), w)
    stroke_line(d, (3.8, 3.8), (4.6, 4.6), w)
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
    sz = 20
    img, d = make_canvas(sz)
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


# ---------------- Set 16 Icone Shortcuts (22x22) ----------------

def sc_globe():
    sz, w = 22, 1.65
    img, d = make_canvas(sz)
    stroke_circle(d, 11, 11, 7.8, w)
    d.ellipse([s(7.4), s(3.2), s(14.6), s(18.8)], outline=255, width=int(round(s(w))))
    stroke_line(d, (3.4, 11.0), (18.6, 11.0), w)
    return sz, finalize(img, sz)


def sc_chat():
    sz, w = 22, 1.65
    img, d = make_canvas(sz)
    stroke_polyline(d, [(4.0, 5.0), (18.0, 5.0), (18.0, 14.5), (9.5, 14.5), (5.5, 18.0), (5.5, 14.5), (4.0, 14.5)], w, closed=True)
    return sz, finalize(img, sz)


def sc_music():
    sz, w = 22, 1.7
    img, d = make_canvas(sz)
    stroke_line(d, (8.2, 16.0), (8.2, 5.8), w)
    stroke_line(d, (17.0, 14.5), (17.0, 4.3), w)
    stroke_line(d, (8.2, 5.8), (17.0, 4.3), w)
    stroke_circle(d, 6.4, 16.4, 2.3, w)
    stroke_circle(d, 15.2, 14.9, 2.3, w)
    return sz, finalize(img, sz)


def sc_video():
    sz, w = 22, 1.65
    img, d = make_canvas(sz)
    stroke_roundrect(d, (3.0, 5.0, 19.0, 17.0), 2.6, w)
    d.polygon([(s(9.2), s(8.2)), (s(14.6), s(11.0)), (s(9.2), s(13.8))], fill=255)
    return sz, finalize(img, sz)


def sc_code():
    sz, w = 22, 1.75
    img, d = make_canvas(sz)
    stroke_polyline(d, [(7.5, 7.0), (3.5, 11.0), (7.5, 15.0)], w)
    stroke_polyline(d, [(14.5, 7.0), (18.5, 11.0), (14.5, 15.0)], w)
    stroke_line(d, (12.2, 5.5), (9.8, 16.5), w)
    return sz, finalize(img, sz)


def sc_mic():
    sz, w = 22, 1.65
    img, d = make_canvas(sz)
    stroke_roundrect(d, (8.4, 3.2, 13.6, 12.2), 2.6, w)
    stroke_arc(d, (5.8, 7.2, 16.2, 15.2), 0, 180, w)
    stroke_line(d, (11.0, 15.2), (11.0, 18.6), w)
    stroke_line(d, (8.0, 18.6), (14.0, 18.6), w)
    return sz, finalize(img, sz)


def sc_mic_off():
    sz, w = 22, 1.65
    img, d = make_canvas(sz)
    stroke_roundrect(d, (8.4, 3.2, 13.6, 12.2), 2.6, w)
    stroke_arc(d, (5.8, 7.2, 16.2, 15.2), 0, 180, w)
    stroke_line(d, (11.0, 15.2), (11.0, 18.6), w)
    stroke_line(d, (8.0, 18.6), (14.0, 18.6), w)
    stroke_line(d, (4.0, 4.0), (18.0, 18.0), 1.9, color=0)
    stroke_line(d, (4.2, 4.2), (17.8, 17.8), 1.65, color=255)
    return sz, finalize(img, sz)


def sc_vol():
    sz, w = 22, 1.65
    img, d = make_canvas(sz)
    d.polygon([(s(3.2), s(8.5)), (s(7.0), s(8.5)), (s(11.4), s(4.8)), (s(11.4), s(17.2)), (s(7.0), s(13.5)), (s(3.2), s(13.5))], fill=255)
    stroke_arc(d, (10.0, 6.4, 15.8, 15.6), 300, 60, w)
    stroke_arc(d, (8.2, 4.2, 18.6, 17.8), 305, 55, w)
    return sz, finalize(img, sz)


def sc_crop():
    sz, w = 22, 1.65
    img, d = make_canvas(sz)
    stroke_polyline(d, [(4.2, 8.2), (4.2, 4.2), (8.2, 4.2)], w)
    stroke_polyline(d, [(13.8, 4.2), (17.8, 4.2), (17.8, 8.2)], w)
    stroke_polyline(d, [(17.8, 13.8), (17.8, 17.8), (13.8, 17.8)], w)
    stroke_polyline(d, [(8.2, 17.8), (4.2, 17.8), (4.2, 13.8)], w)
    stroke_circle(d, 11.0, 11.0, 2.3, w)
    return sz, finalize(img, sz)


def sc_lock():
    sz, w = 22, 1.65
    img, d = make_canvas(sz)
    stroke_roundrect(d, (5.0, 10.0, 17.0, 18.6), 2.2, w)
    stroke_arc(d, (7.4, 3.6, 14.6, 12.2), 180, 360, w)
    stroke_line(d, (7.4, 7.8), (7.4, 10.0), w)
    stroke_line(d, (14.6, 7.8), (14.6, 10.0), w)
    return sz, finalize(img, sz)


def sc_pulse():
    sz, w = 22, 1.75
    img, d = make_canvas(sz)
    stroke_polyline(d, [(3.0, 11.5), (6.5, 11.5), (8.8, 5.2), (12.8, 17.0), (15.2, 11.5), (19.0, 11.5)], w)
    return sz, finalize(img, sz)


def sc_folder():
    sz, w = 22, 1.65
    img, d = make_canvas(sz)
    stroke_polyline(d, [(3.5, 5.5), (9.2, 5.5), (11.0, 7.6), (18.5, 7.6), (18.5, 17.2), (3.5, 17.2)], w, closed=True)
    return sz, finalize(img, sz)


def sc_gamepad():
    sz, w = 22, 1.65
    img, d = make_canvas(sz)
    stroke_roundrect(d, (3.2, 6.8, 18.8, 15.8), 4.2, w)
    stroke_line(d, (6.4, 11.3), (9.4, 11.3), 1.5)
    stroke_line(d, (7.9, 9.8), (7.9, 12.8), 1.5)
    d.ellipse([s(13.4), s(9.4), s(15.0), s(11.0)], fill=255)
    d.ellipse([s(15.2), s(11.4), s(16.8), s(13.0)], fill=255)
    return sz, finalize(img, sz)


def sc_display():
    sz, w = 22, 1.65
    img, d = make_canvas(sz)
    stroke_roundrect(d, (3.4, 4.4, 18.6, 14.8), 2.2, w)
    stroke_line(d, (11.0, 14.8), (11.0, 18.0), w)
    stroke_line(d, (7.4, 18.0), (14.6, 18.0), w)
    return sz, finalize(img, sz)


def sc_play():
    sz = 22
    img, d = make_canvas(sz)
    d.polygon([(s(7.0), s(5.0)), (s(17.2), s(11.0)), (s(7.0), s(17.0))], fill=255)
    return sz, finalize(img, sz)


def sc_terminal():
    sz, w = 22, 1.65
    img, d = make_canvas(sz)
    stroke_roundrect(d, (3.4, 4.8, 18.6, 17.2), 2.4, w)
    stroke_polyline(d, [(6.8, 8.6), (10.0, 11.0), (6.8, 13.4)], w)
    stroke_line(d, (11.6, 13.4), (15.2, 13.4), w)
    return sz, finalize(img, sz)


def sc_gear():
    sz = 22
    img, d = make_canvas(sz)
    for deg in range(0, 360, 45):
        rad = math.radians(deg)
        p1 = (11.0 + math.cos(rad) * 5.8, 11.0 + math.sin(rad) * 5.8)
        p2 = (11.0 + math.cos(rad) * 8.2, 11.0 + math.sin(rad) * 8.2)
        stroke_line(d, p1, p2, 2.2)
    d.ellipse([s(4.8), s(4.8), s(17.2), s(17.2)], fill=255)
    d.ellipse([s(7.4), s(7.4), s(14.6), s(14.6)], fill=0)
    return sz, finalize(img, sz)


# ---------------- Icone Meteo scalabili (22x22 e 40x40) ----------------

def draw_wx_icon(kind: str, sz: int):
    # Disegno normalizzato su griglia 24x24 e poi scalato al target sz
    img = Image.new("L", (24 * SCALE, 24 * SCALE), 0)
    d = ImageDraw.Draw(img)
    w = 1.85 if sz <= 24 else 1.55

    if kind == "sun":
        stroke_circle(d, 12, 12, 4.3, w)
        for deg in range(0, 360, 45):
            rad = math.radians(deg)
            stroke_line(
                d,
                (12 + math.cos(rad) * 6.8, 12 + math.sin(rad) * 6.8),
                (12 + math.cos(rad) * 9.0, 12 + math.sin(rad) * 9.0),
                w,
            )
    elif kind == "moon":
        stroke_arc(d, (4.8, 4.4, 19.6, 19.6), 45, 290, w)
        stroke_arc(d, (9.4, 3.8, 20.6, 15.0), 85, 225, w)
    elif kind == "partly":
        stroke_arc(d, (4.2, 4.4, 12.4, 12.6), 160, 355, w)
        stroke_line(d, (8.3, 2.0), (8.3, 3.0), w)
        stroke_line(d, (2.0, 8.5), (3.0, 8.5), w)
        stroke_line(d, (3.8, 4.0), (4.6, 4.8), w)
        stroke_arc(d, (8.0, 9.0, 17.6, 18.2), 185, 355, w)
        stroke_arc(d, (14.4, 11.4, 21.0, 18.6), 250, 90, w)
        stroke_arc(d, (4.2, 12.0, 10.8, 18.6), 90, 275, w)
        stroke_line(d, (7.4, 18.6), (17.8, 18.6), w)
    elif kind == "cloud":
        stroke_arc(d, (7.2, 6.8, 17.2, 16.4), 185, 355, w)
        stroke_arc(d, (13.6, 9.8, 20.6, 17.4), 250, 90, w)
        stroke_arc(d, (3.4, 10.4, 10.4, 17.4), 90, 275, w)
        stroke_line(d, (6.8, 17.4), (17.2, 17.4), w)
    elif kind == "rain":
        stroke_arc(d, (7.2, 5.0, 17.2, 14.4), 185, 355, w)
        stroke_arc(d, (13.6, 8.0, 20.4, 15.2), 250, 90, w)
        stroke_arc(d, (3.6, 8.6, 10.4, 15.2), 90, 275, w)
        stroke_line(d, (6.8, 15.2), (17.2, 15.2), w)
        for rx in (7.8, 12.0, 16.2):
            stroke_line(d, (rx, 17.4), (rx - 1.2, 20.4), w)
    elif kind == "snow":
        stroke_arc(d, (7.2, 5.0, 17.2, 14.4), 185, 355, w)
        stroke_arc(d, (13.6, 8.0, 20.4, 15.2), 250, 90, w)
        stroke_arc(d, (3.6, 8.6, 10.4, 15.2), 90, 275, w)
        stroke_line(d, (6.8, 15.2), (17.2, 15.2), w)
        for sx, sy in ((8.0, 18.8), (12.0, 19.6), (16.0, 18.8)):
            d.ellipse([s(sx - 1.0), s(sy - 1.0), s(sx + 1.0), s(sy + 1.0)], fill=255)
    else:  # storm
        stroke_arc(d, (7.2, 4.8, 17.2, 14.2), 185, 355, w)
        stroke_arc(d, (13.6, 7.8, 20.4, 15.0), 250, 90, w)
        stroke_arc(d, (3.6, 8.4, 10.4, 15.0), 90, 275, w)
        stroke_line(d, (6.8, 15.0), (17.2, 15.0), w)
        stroke_polyline(d, [(13.0, 15.2), (10.2, 18.6), (13.0, 18.6), (10.8, 21.6)], w)

    return sz, finalize(img, sz)


def icon_arrow_down():
    sz, w = 14, 1.75
    img, d = make_canvas(sz)
    stroke_line(d, (7.0, 2.5), (7.0, 11.2), w)
    stroke_polyline(d, [(3.5, 7.8), (7.0, 11.4), (10.5, 7.8)], w)
    return sz, finalize(img, sz)


def icon_arrow_up():
    sz, w = 14, 1.75
    img, d = make_canvas(sz)
    stroke_line(d, (7.0, 11.5), (7.0, 2.8), w)
    stroke_polyline(d, [(3.5, 6.2), (7.0, 2.6), (10.5, 6.2)], w)
    return sz, finalize(img, sz)


def icon_arrow_left():
    sz, w = 14, 1.7
    img, d = make_canvas(sz)
    stroke_line(d, (11.5, 7.0), (2.8, 7.0), w)
    stroke_polyline(d, [(6.2, 3.5), (2.6, 7.0), (6.2, 10.5)], w)
    return sz, finalize(img, sz)


def generate_icons():
    icons = [
        ("ic_arrow_down", icon_arrow_down()),
        ("ic_arrow_up", icon_arrow_up()),
        ("ic_arrow_left", icon_arrow_left()),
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
        # 17 icone shortcut (B3 + C2)
        ("ic_sc_globe", sc_globe()),
        ("ic_sc_chat", sc_chat()),
        ("ic_sc_music", sc_music()),
        ("ic_sc_video", sc_video()),
        ("ic_sc_code", sc_code()),
        ("ic_sc_mic", sc_mic()),
        ("ic_sc_mic_off", sc_mic_off()),
        ("ic_sc_vol", sc_vol()),
        ("ic_sc_crop", sc_crop()),
        ("ic_sc_lock", sc_lock()),
        ("ic_sc_pulse", sc_pulse()),
        ("ic_sc_folder", sc_folder()),
        ("ic_sc_gamepad", sc_gamepad()),
        ("ic_sc_display", sc_display()),
        ("ic_sc_play", sc_play()),
        ("ic_sc_terminal", sc_terminal()),
        ("ic_sc_gear", sc_gear()),
        # Icone meteo (22px per ore/giorni e 40px per card attuale)
        ("ic_wx_sun", draw_wx_icon("sun", 22)),
        ("ic_wx_moon", draw_wx_icon("moon", 22)),
        ("ic_wx_partly", draw_wx_icon("partly", 22)),
        ("ic_wx_cloud", draw_wx_icon("cloud", 22)),
        ("ic_wx_rain", draw_wx_icon("rain", 22)),
        ("ic_wx_snow", draw_wx_icon("snow", 22)),
        ("ic_wx_storm", draw_wx_icon("storm", 22)),
        ("ic_wx_sun_lg", draw_wx_icon("sun", 40)),
        ("ic_wx_moon_lg", draw_wx_icon("moon", 40)),
        ("ic_wx_partly_lg", draw_wx_icon("partly", 40)),
        ("ic_wx_cloud_lg", draw_wx_icon("cloud", 40)),
        ("ic_wx_rain_lg", draw_wx_icon("rain", 40)),
        ("ic_wx_snow_lg", draw_wx_icon("snow", 40)),
        ("ic_wx_storm_lg", draw_wx_icon("storm", 40)),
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
