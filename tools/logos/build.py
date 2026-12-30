"""Fabrique assets/logos.ttf, la police des logos de l'arbre, à partir de tools/logos/svg.

    pip install fonttools
    python tools/logos/build.py

Tracés : Simple Icons (CC0). Les marques restent à leurs propriétaires.
SSH, VNC, iLO, Sophos, Aruba, HPE, vCenter, ESXi et Hyper-V n'ont pas de logo libre :
leurs pastilles sont dessinées ici et n'imitent pas le logo officiel.
Un logo ajouté se déclare aussi dans crates/hublot/src/logos.rs.
"""
import math
import pathlib
import re

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.recordingPen import RecordingPen
from fontTools.pens.reverseContourPen import ReverseContourPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.svgLib.path import parse_path

HERE = pathlib.Path(__file__).parent
OUT = HERE.parents[1] / "assets" / "logos.ttf"
EM = 2048  # Comme Segoe Fluent Icons : même taille et même ligne de base.
FIRST = 0xF0000

# L'ordre fixe les codes : ajouter à la fin.
WHOLE = (
    "windows powershell proxmox dell fortinet ubiquiti"
    " mikrotik pfsense opnsense linux ubuntu debian redhat docker grafana truenas citrix nutanix"
).split()
# Noms en toutes lettres, illisibles en petit : leurs premières lettres sur une pastille.
LETTERS = {"synology": 4.0, "veeam": 4.7, "vmware": 9.4, "qnap": 5.6}


def contours(name):
    d = re.search(r' d="([^"]+)"', (HERE / "svg" / f"{name}.svg").read_text(encoding="utf8")).group(1)
    pen = RecordingPen()
    parse_path(d, pen)
    out, cur = [], []
    for op in pen.value:
        cur.append(op)
        if op[0] in ("closePath", "endPath"):
            out.append(cur)
            cur = []
    return out


def bounds(shapes):
    pen = BoundsPen(None)
    for s in shapes:
        rec = RecordingPen()
        rec.value = s
        rec.replay(pen)
    return pen.bounds


def fit(shapes, box):
    """Agrandit et centre les tracés dans `box` (repère SVG de 24, y vers le bas)."""
    x0, y0, x1, y1 = bounds(shapes)
    bx0, by0, bx1, by1 = box
    k = min((bx1 - bx0) / (x1 - x0), (by1 - by0) / (y1 - y0))
    dx = (bx0 + bx1 - k * (x0 + x1)) / 2
    dy = (by0 + by1 - k * (y0 + y1)) / 2
    return moved(shapes, (k, 0, 0, k, dx, dy))


def moved(shapes, t):
    out = []
    for s in shapes:
        rec = RecordingPen()
        src = RecordingPen()
        src.value = s
        src.replay(TransformPen(rec, t))
        out.append(rec.value)
    return out


def area(shape):
    """Aire signée : le signe donne le sens de parcours."""
    pts = [p for _, args in shape for p in args]
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(pts, pts[1:] + pts[:1]))


def poly(*pts, hole=False):
    if (area([("lineTo", pts)]) > 0) == hole:
        pts = pts[::-1]
    return [("moveTo", (pts[0],)), *(("lineTo", (p,)) for p in pts[1:]), ("closePath", ())]


def rect(x0, y0, x1, y1, hole=False):
    return poly((x0, y0), (x1, y0), (x1, y1), (x0, y1), hole=hole)


def rounded(x0, y0, x1, y1, r):
    k = r * 0.4477
    return [
        ("moveTo", ((x0 + r, y0),)),
        ("lineTo", ((x1 - r, y0),)),
        ("curveTo", ((x1 - k, y0), (x1, y0 + k), (x1, y0 + r))),
        ("lineTo", ((x1, y1 - r),)),
        ("curveTo", ((x1, y1 - k), (x1 - k, y1), (x1 - r, y1))),
        ("lineTo", ((x0 + r, y1),)),
        ("curveTo", ((x0 + k, y1), (x0, y1 - k), (x0, y1 - r))),
        ("lineTo", ((x0, y0 + r),)),
        ("curveTo", ((x0, y0 + k), (x0 + k, y0), (x0 + r, y0))),
        ("closePath", ()),
    ]


def carved(shapes):
    """Tracés prêts à être évidés : le contour extérieur tourne à l'inverse de la pastille."""
    biggest = max(shapes, key=lambda s: abs(area(s)))
    if area(biggest) < 0:
        return shapes
    out = []
    for s in shapes:
        src, rec = RecordingPen(), RecordingPen()
        src.value = s
        src.replay(ReverseContourPen(rec))
        out.append(rec.value)
    return out


TILE = rounded(0.5, 0.5, 23.5, 23.5, 4.5)
ROUND = [(math.cos(math.tau * i / 24), math.sin(math.tau * i / 24)) for i in range(24)]


def waves(x, y, radii, width=2.3):
    """Arcs d'un quart de tour, ouverts vers le haut."""
    turn = [math.radians(-135 + 90 * i / 12) for i in range(13)]
    for r in radii:
        out = [(x + r * math.cos(a), y + r * math.sin(a)) for a in turn]
        back = [(x + (r - width) * math.cos(a), y + (r - width) * math.sin(a)) for a in reversed(turn)]
        yield poly(*out, *back, hole=True)


def letter(name, x, y, w, h, t):
    """Capitale évidée d'un seul tenant, de trait `t`."""
    m, c = (h - t) / 2, w / 2
    pts = {
        "H": [(0, 0), (t, 0), (t, m), (w - t, m), (w - t, 0), (w, 0), (w, h), (w - t, h), (w - t, m + t), (t, m + t), (t, h), (0, h)],
        "V": [(0, 0), (t, 0), (c, h * 0.66), (w - t, 0), (w, 0), (c + t / 2, h), (c - t / 2, h)],
        "C": [(0, 0), (w, 0), (w, t), (t, t), (t, h - t), (w, h - t), (w, h), (0, h)],
        "E": [(0, 0), (w, 0), (w, t), (t, t), (t, m), (w * 0.9, m), (w * 0.9, m + t), (t, m + t), (t, h - t), (w, h - t), (w, h), (0, h)],
    }[name]
    return poly(*[(x + a, y + b) for a, b in pts], hole=True)


def letter_p(x, y, w, h, t):
    low = h * 0.62
    pts = [(0, 0), (w, 0), (w, low), (t, low), (t, h), (0, h)]
    yield poly(*[(x + a, y + b) for a, b in pts], hole=True)
    yield rect(x + t, y + t, x + w - t, y + low - t)


def glyphs():
    for name in WHOLE:
        yield name, fit(contours(name), (0.4, 0.4, 23.6, 23.6))
    # Le pont de Cisco, sans le nom.
    yield "cisco", fit([c for c in contours("cisco") if bounds([c])[3] < 12.5], (0, 0, 24, 24))
    for name, right in LETTERS.items():
        part = [c for c in contours(name) if bounds([c])[2] < right]
        yield name, [TILE, *carved(fit(part, (3.2, 4.2, 20.8, 19.8)))]
    prompt = poly((4.4, 6.2), (7.0, 6.2), (12.6, 11.6), (7.0, 17.0), (4.4, 17.0), (10.0, 11.6), hole=True)
    yield "ssh", [TILE, prompt, rect(12.8, 15.6, 19.8, 17.8, hole=True)]
    screen = rounded(0.5, 1.5, 23.5, 18.5, 3)
    v = poly((6.4, 5), (9.2, 5), (12, 12.2), (14.8, 5), (17.6, 5), (13.4, 15), (10.6, 15), hole=True)
    yield "vnc", [screen, v, rect(6.5, 20.3, 17.5, 22.6)]
    yield "ilo", [
        rounded(0, 3.5, 24, 20.5, 2.5),
        rect(3.0, 7.0, 5.0, 8.8, hole=True),
        rect(3.0, 10.2, 5.0, 17, hole=True),
        poly((7.2, 7.0), (9.2, 7.0), (9.2, 15.1), (12.4, 15.1), (12.4, 17), (7.2, 17), hole=True),
        rect(13.8, 7.0, 21, 17, hole=True),
        rect(15.8, 8.9, 19, 15.1),
    ]
    shield = [
        ("moveTo", ((1.5, 1),)),
        ("lineTo", ((22.5, 1),)),
        ("lineTo", ((22.5, 12.5),)),
        ("curveTo", ((22.5, 18), (17.5, 21.5), (12, 23.5))),
        ("curveTo", ((6.5, 21.5), (1.5, 18), (1.5, 12.5))),
        ("closePath", ()),
    ]
    s = [(7, 4.6), (17.2, 4.6), (17.2, 7.2), (9.8, 7.2), (9.8, 9.9), (17.2, 9.9), (17.2, 17.8)]
    s += [(6.8, 17.8), (6.8, 15.2), (14.4, 15.2), (14.4, 12.5), (7, 12.5)]
    yield "sophos", [shield, poly(*s, hole=True)]
    yield "openvpn", fit(contours("openvpn"), (0.4, 0.4, 23.6, 23.6))
    # Des ondes au-dessus d'une borne : le réseau sans fil d'Aruba.
    yield "aruba", [TILE, *waves(12, 17.6, (12.6, 8.0)), poly(*[(12 + 2.3 * x, 17.6 + 2.3 * y) for x, y in ROUND], hole=True)]
    yield "hpe", [
        rounded(0, 3.5, 24, 20.5, 2.5),
        letter("H", 2.6, 7.4, 5.4, 9.2, 1.7),
        *letter_p(9.4, 7.4, 5.2, 9.2, 1.7),
        letter("E", 16, 7.4, 5.2, 9.2, 1.7),
    ]
    yield "vcenter", [TILE, letter("V", 2.8, 6.2, 9.0, 11.6, 2.7), letter("C", 13, 6.2, 8.0, 11.6, 2.4)]
    # Trois lames de serveur : l'hôte lui-même.
    yield "esxi", [
        s
        for y in (1.5, 9, 16.5)
        for s in (rounded(0.5, y, 23.5, y + 6, 1.5), rect(3.4, y + 2.1, 11.4, y + 3.9, hole=True), rect(17.4, y + 2, 19.6, y + 4, hole=True))
    ]
    yield "hyperv", [TILE, letter("H", 3.0, 6.2, 8.0, 11.6, 2.5), letter("V", 12.2, 6.2, 9.0, 11.6, 2.7)]


def main():
    names, cmap, glyf, metrics = [".notdef"], {}, {".notdef": TTGlyphPen(None).glyph()}, {".notdef": (EM, 0)}
    k = EM / 24
    for i, (name, shapes) in enumerate(glyphs()):
        pen = TTGlyphPen(None)
        # Le repère SVG descend, celui de la police monte.
        out = TransformPen(Cu2QuPen(pen, max_err=1.0), (k, 0, 0, -k, 0, EM))
        for s in shapes:
            rec = RecordingPen()
            rec.value = s
            rec.replay(out)
        names.append(name)
        cmap[FIRST + i] = name
        glyf[name] = pen.glyph()
        metrics[name] = (EM, glyf[name].xMin if hasattr(glyf[name], "xMin") else 0)
        print(f"U+{FIRST + i:X} {name}")
    fb = FontBuilder(EM, isTTF=True)
    fb.setupGlyphOrder(names)
    fb.setupCharacterMap(cmap)
    fb.setupGlyf(glyf)
    fb.setupHorizontalMetrics(metrics)
    fb.setupHorizontalHeader(ascent=EM, descent=0)
    fb.setupNameTable({"familyName": "Hublot Logos", "styleName": "Regular"})
    fb.setupOS2(sTypoAscender=EM, sTypoDescender=0, usWinAscent=EM, usWinDescent=0)
    fb.setupPost()
    # Date fixe : la même source donne le même fichier.
    fb.setupHead(unitsPerEm=EM, created=0, modified=0)
    fb.font.recalcTimestamp = False
    fb.save(OUT)
    print(OUT.name, OUT.stat().st_size, "octets")


main()
