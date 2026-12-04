#!/usr/bin/env python3
"""
Genera i font dell'app desktop (pc-agent/assets/fonts/) dal font variabile Google Sans Flex.

- Pesi ExtraLight 200 / Light 300 / Regular 400 / Medium 500, tutti alla stessa dimensione ottica (opsz 18,
  il valore predefinito del font). Le istanze precedenti usavano opsz 14 per Regular e Medium:
  tratti piu' spessi del dovuto, testo che sembrava "in grassetto".
- egui non applica le feature OpenType: le cifre 0-9 vengono rimappate sui glifi tabulari
  (zero.tf ... nine.tf), cosi' i numeri che cambiano non "ballano".
- Stessi caratteri dei font precedenti (latino esteso, punteggiatura, simboli usati dall'app).

Uso (dalla radice del repository):  python pc-agent/tools/gen_app_fonts.py
Richiede: pip install fonttools
"""
import pathlib
import sys

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

REPO = pathlib.Path(__file__).resolve().parents[2]
SRC = REPO / "assets" / "fonts" / "GoogleSansFlex" / "GoogleSansFlex-Variable.ttf"
DST = REPO / "pc-agent" / "assets" / "fonts"

WEIGHTS = {"ExtraLight": 200, "Light": 300, "Regular": 400, "Medium": 500}
OPSZ = 18.0
DIGITS = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"]

# Latino completo (anche vietnamita), diacritici, punteggiatura, apici/pedici, valute, frecce:
# titoli di brani e nomi di citta' possono contenere caratteri non italiani.
KEEP = set(range(0x20, 0x7F)) | set(range(0xA0, 0x250)) | set(range(0x2B0, 0x370))
KEEP |= set(range(0x1E00, 0x1F00)) | set(range(0x2000, 0x20D0)) | set(range(0x2190, 0x2200))
KEEP |= {0x3BC, 0x2122, 0x2212}


def build(style: str, wght: int) -> None:
    var = TTFont(str(SRC))
    inst = instancer.instantiateVariableFont(
        var, {"wght": wght, "opsz": OPSZ, "wdth": 100, "ROND": 0, "slnt": 0}
    )
    unicodes = sorted(u for u in KEEP if u in inst.getBestCmap())
    opts = subset.Options()
    opts.layout_features = ["*"]
    opts.name_IDs = ["*"]
    opts.notdef_outline = True
    opts.glyph_names = True
    sub = subset.Subsetter(options=opts)
    sub.populate(unicodes=unicodes, glyphs=[d + ".tf" for d in DIGITS])
    sub.subset(inst)

    hmtx = inst["hmtx"]
    widths = set()
    for table in inst["cmap"].tables:
        if not table.isUnicode():
            continue
        for i, d in enumerate(DIGITS):
            tf = d + ".tf"
            if tf not in hmtx.metrics:
                sys.exit(f"[font] glifo {tf} mancante")
            table.cmap[0x30 + i] = tf
            widths.add(hmtx[tf][0])
    if len(widths) != 1:
        sys.exit(f"[font] cifre tabulari di larghezza diversa: {widths}")
    inst["OS/2"].usWeightClass = wght

    out = DST / f"GoogleSansFlex-{style}.ttf"
    inst.save(str(out))
    print(f"[font] {out.name}: wght {wght}, opsz {OPSZ:g}, {len(unicodes)} caratteri, "
          f"cifre tabulari larghe {widths.pop()}")


if __name__ == "__main__":
    DST.mkdir(parents=True, exist_ok=True)
    for style, wght in WEIGHTS.items():
        build(style, wght)
