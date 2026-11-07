"""The Gory Matter logo (D-120): letters of our own, a blocky chamfered 80s face, cap 100, and
three looks in one SVG, picked by a class on it: chrome (the sunset and grid, chrome GORY with
blood over its O, hot MATTER dripping), neon (a sign in the page's pink and ice), slasher (bone
GORY drowned in blood, toxic MATTER on a tape box's stripes). No fonts, no images.

    python3 crates/play/web/logo.py [LOOK]           the SVG on stdout
    python3 crates/play/web/logo.py LOOK --into PAGE  replace the page's logo with it

The game page holds the output; the hub (`/hub`, crates/play/src/main.rs) cuts it from the page.
"""
import math
import sys


H = 100   # cap height
S = 23    # stroke
C = 18    # outer chamfer
CI = 6    # inner chamfer
GAP = 9   # between letters


class P(list):
    """A polygon; a letter with a hole is its outline + the hole, wound the other way."""
    def __add__(self, o):
        return Polys([self, P(reversed(o))])


class Polys(list):
    pass


def poly(pts):
    return P(pts)


def draw(polys, dx, dy=0):
    if isinstance(polys, P):
        polys = [polys]
    out = []
    for pts in polys:
        for i, (x, y) in enumerate(pts):
            out.append(("M" if i == 0 else "L") + f"{round(x + dx, 1):g} {round(y + dy, 1):g}")
        out.append("Z")
    return "".join(out)


def rect_ch(x0, y0, x1, y1, c):
    return [(x0 + c, y0), (x1 - c, y0), (x1, y0 + c), (x1, y1 - c), (x1 - c, y1), (x0 + c, y1), (x0, y1 - c), (x0, y0 + c)]


def G(w=84):
    bar = 47
    return [poly([(C, 0), (w - C, 0), (w, C), (w, 33), (w - S, 33), (w - S, S), (S + CI, S), (S, S + CI),
                  (S, H - S - CI), (S + CI, H - S), (w - S, H - S), (w - S, bar + S), (w * 0.47, bar + S),
                  (w * 0.47, bar), (w, bar), (w, H - C), (w - C, H), (C, H), (0, H - C), (0, C)])], w


def O(w=84):
    return [poly(rect_ch(0, 0, w, H, C)) + poly(rect_ch(S, S, w - S, H - S, CI))], w


def R(w=82):
    mid = 64  # the bowl's bottom
    return [poly([(0, 0), (w - C, 0), (w, C), (w, mid - 20), (w - 9, mid - 11), (w, mid - 2), (w, H), (w - S, H),
                  (w - S, mid), (S, mid), (S, H), (0, H)])
            + poly([(S, S), (w - S - CI, S), (w - S, S + CI), (w - S, mid - S), (S, mid - S)])], w


def Y(w=86):
    j = 38
    return [poly([(0, 0), (S, 0), (S, j), (w - S, j), (w - S, 0), (w, 0), (w, j + S - 10), (w - 12, j + S + 2),
                  (w / 2 + S / 2, j + S + 2), (w / 2 + S / 2, H), (w / 2 - S / 2, H), (w / 2 - S / 2, j + S + 2),
                  (12, j + S + 2), (0, j + S - 10)])], w


def M(w=104):
    return [poly([(0, H), (0, C), (C, 0), (w - C, 0), (w, C), (w, H), (w - S, H), (w - S, S), (w / 2 + S / 2, S),
                  (w / 2 + S / 2, H - 14), (w / 2 - S / 2, H - 14), (w / 2 - S / 2, S), (S, S), (S, H)])], w


def A(w=84):
    mid = 64
    return [poly([(0, H), (0, C), (C, 0), (w - C, 0), (w, C), (w, H), (w - S, H), (w - S, mid), (S, mid), (S, H)])
            + poly([(S + CI, S), (w - S - CI, S), (w - S, S + CI), (w - S, mid - S), (S, mid - S), (S, S + CI)])], w


def T(w=80):
    return [poly([(0, 0), (w, 0), (w, S), (w / 2 + S / 2, S), (w / 2 + S / 2, H), (w / 2 - S / 2, H),
                  (w / 2 - S / 2, S), (0, S)])], w


def E(w=70):
    m0, m1 = H / 2 - S / 2, H / 2 + S / 2
    return [poly([(C, 0), (w, 0), (w, S), (S, S), (S, m0), (w - 10, m0), (w - 10, m1), (S, m1), (S, H - S), (w, H - S),
                  (w, H), (C, H), (0, H - C), (0, C)])], w


FACE = {"G": G, "O": O, "R": R, "Y": Y, "M": M, "A": A, "T": T, "E": E}


def word(text, gap=GAP):
    """The word as one path (even-odd for the holes), laid along x from 0; and its width."""
    x = 0
    out = []
    for ch in text:
        paths, w = FACE[ch]()
        for d in paths:
            out.append(draw(d, x))
        x += w + gap
    return "".join(out), x - gap


GORY, GW = word("GORY")
MATTER, MW = word("MATTER")

VW, VH = 600, 300
SKEW = -11
TAN = math.tan(math.radians(SKEW))

# GORY big over MATTER, both the same width
GS = 1.24
MS = GS * GW / MW
GX = (VW - GW * GS) / 2 + 9
GY = 34
MY = GY + 100 * GS + 20
MX = (VW - MW * MS) / 2 + 9
G_BOTTOM = GY + 100 * GS
M_BOTTOM = MY + 100 * MS


def place(x, y, s, slant=f"skewX({SKEW})"):
    return f"translate({x:.1f} {y:.1f}) {slant} scale({s:.4f})"


G_AT = place(GX, GY, GS)
M_AT = place(MX, MY, MS)


def bx(x0, ux, s):
    """Where a word's unit x at its bottom edge lands, the skew taken in."""
    return x0 + (ux + TAN * 100) * s


def f(v):
    return f"{v:.1f}".rstrip("0").rstrip(".")


def drips(at_y, xs):
    """Drips hanging from an edge at y: (x, length, width) each, as one path."""
    d = []
    for x, ln, w in xs:
        r = w / 2
        top = at_y - 2
        d.append(
            f"M{f(x - w * 0.9)} {f(top)}"
            f"C{f(x - w * 0.55)} {f(top + 3)} {f(x - r * 0.55)} {f(top + ln * 0.35)} {f(x - r * 0.6)} {f(at_y + ln - r * 1.2)}"
            f"A{f(r)} {f(r * 1.15)} 0 1 0 {f(x + r * 0.6)} {f(at_y + ln - r * 1.2)}"
            f"C{f(x + r * 0.55)} {f(top + ln * 0.35)} {f(x + w * 0.55)} {f(top + 3)} {f(x + w * 0.9)} {f(top)}Z"
        )
    return "".join(d)


def cap(x0, x1, top, runs, edge=10):
    """Blood over letters' tops from x0 to x1 (unit space): a wavy edge, and runs (x, depth, width)."""
    d = [f"M{f(x0 - 4)} {f(top - 6)}H{f(x1 + 4)}V{f(top + edge - 1)}"]
    x = x1 + 4
    for rx, depth, w in sorted(runs, key=lambda r: -r[0]):
        d.append(f"Q{f((x + rx + w) / 2)} {f(top + edge + 4)} {f(rx + w)} {f(top + edge)}")
        d.append(f"C{f(rx + w * 0.7)} {f(top + edge + depth * 0.5)} {f(rx + w * 0.55)} {f(top + depth - w * 0.6)} {f(rx + w * 0.55)} {f(top + depth - w * 0.6)}")
        d.append(f"A{f(w * 0.62)} {f(w * 0.7)} 0 1 1 {f(rx - w * 0.55)} {f(top + depth - w * 0.6)}")
        d.append(f"C{f(rx - w * 0.55)} {f(top + depth * 0.5)} {f(rx - w * 0.7)} {f(top + edge + 2)} {f(rx - w)} {f(top + edge)}")
        x = rx - w
    d.append(f"Q{f((x + x0) / 2)} {f(top + edge - 4)} {f(x0 - 4)} {f(top + edge - 1)}Z")
    return "".join(d)


def star(x, y, r):
    """A four-pointed glint."""
    k = r * 0.16
    return (f"M{f(x)} {f(y - r)}L{f(x + k)} {f(y - k)}L{f(x + r)} {f(y)}L{f(x + k)} {f(y + k)}"
            f"L{f(x)} {f(y + r)}L{f(x - k)} {f(y + k)}L{f(x - r)} {f(y)}L{f(x - k)} {f(y - k)}Z")


def grad(id_, stops, attrs='x1="0" y1="0" x2="0" y2="1"'):
    return (f'<linearGradient id="{id_}" {attrs}>'
            + "".join(f'<stop offset="{o}" stop-color="{c}"/>' for o, c in stops) + "</linearGradient>")


INK = "#12051f"


def chrome(a):
    """The sunset and its grid; GORY in chrome, extruded, blood over its O; MATTER hot, dripping."""
    horizon, sun_cy, sun_r = 186, 116, 110
    a('<g class="look chrome">')
    a(f'<circle cx="300" cy="{sun_cy}" r="{sun_r}" fill="url(#gm-sun)" mask="url(#gm-sun-m)"/>')
    lines = [f"M{f(300 + i * 9)} {horizon}L{f(300 + i * 70)} {VH}" for i in range(-9, 10)]
    y, step = horizon + 4, 4
    while y < VH:
        lines.append(f"M0 {f(y)}H{VW}")
        step *= 1.45
        y += step
    a('<g mask="url(#gm-fade-m)">')
    a(f'<rect y="{horizon}" width="{VW}" height="{VH - horizon}" fill="#1a0630" opacity=".85"/>')
    a(f'<path d="{"".join(lines)}" stroke="#ff3fa4" stroke-width="1.6" fill="none" opacity=".8"/>')
    a(f'<path d="M0 {horizon}H{VW}" stroke="#ffd0ea" stroke-width="2"/>')
    a("</g>")
    for i in range(8, 0, -1):
        a(f'<use href="#gm-gory" transform="translate({f(i)} {f(i)}) {G_AT}" fill="{INK}" stroke="{INK}" stroke-width="{f(8 / GS)}" stroke-linejoin="round"/>')
    a(f'<use href="#gm-gory" transform="{G_AT}" fill="url(#gm-chrome)" stroke="{INK}" stroke-width="{f(10 / GS)}" stroke-linejoin="round" paint-order="stroke"/>')
    a(f'<use href="#gm-gory" transform="{G_AT}" fill="none" stroke="#fff" stroke-width="{f(1.6 / GS)}" stroke-linejoin="round"/>')
    cap_o = cap(93, 177, 0, [(103, 62, 6), (126, 17, 5), (147, 12, 4), (166, 44, 5)])
    a(f'<g transform="{G_AT}" clip-path="url(#gm-clip-gory)"><path d="{cap_o}" fill="url(#gm-blood)"/></g>')
    a(f'<use href="#gm-matter" transform="translate(6 6) {M_AT}" fill="{INK}" stroke="{INK}" stroke-width="{f(8 / MS)}" stroke-linejoin="round"/>')
    a(f'<use href="#gm-matter" transform="{M_AT}" fill="url(#gm-hot)" stroke="{INK}" stroke-width="{f(7 / MS)}" stroke-linejoin="round" paint-order="stroke"/>')
    a(f'<use href="#gm-matter" transform="{M_AT}" fill="none" stroke="#fff" stroke-width="{f(1.4 / MS)}" stroke-linejoin="round" opacity=".8"/>')
    a(f'<path d="{drips(M_BOTTOM + 1, [(bx(MX, 246, MS), 24, 9), (bx(MX, 419, MS), 13, 6), (bx(MX, 534, MS), 34, 10)])}" fill="url(#gm-blood)" stroke="#2a0005" stroke-width="1.2"/>')
    # a glint on the Y's arm
    a(f'<path d="{star(GX + 352 * GS + 4, GY + 2, 15)}" fill="#fff"/><circle cx="{f(GX + 352 * GS + 4)}" cy="{GY + 2}" r="3" fill="#fff"/>')
    a("</g>")


def neon(a):
    """A neon sign: GORY in pink tube, MATTER in ice, a red drip off the O; glowing."""
    a('<g class="look neon">')
    a(f'<ellipse cx="300" cy="150" rx="290" ry="140" fill="url(#gm-wall)"/>')
    drip = drips(25.5, [(128, 42, 13), (146, 18, 8)])
    for fill_, colour, d_use in (("#ff3fa4", "#ffd3ec", "gm-gory"), ("#38f2ff", "#d8fdff", "gm-matter")):
        at, s = (G_AT, GS) if d_use == "gm-gory" else (M_AT, MS)
        a(f'<use href="#{d_use}" transform="{at}" fill="{fill_}" fill-opacity=".1" stroke="{fill_}" stroke-width="{f(9 / s)}" stroke-linejoin="round" filter="url(#gm-glow)" opacity=".8"/>')
        a(f'<use href="#{d_use}" transform="{at}" fill="none" stroke="{fill_}" stroke-width="{f(5 / s)}" stroke-linejoin="round"/>')
        a(f'<use href="#{d_use}" transform="{at}" fill="none" stroke="{colour}" stroke-width="{f(1.6 / s)}" stroke-linejoin="round"/>')
    a(f'<g transform="{G_AT}"><path d="{drip}" fill="#ff1a2a" filter="url(#gm-glow)"/>'
      f'<path d="{drip}" fill="#ff2a3a" stroke="#ffc0c8" stroke-width="{f(1.4 / GS)}"/></g>')
    a("</g>")


def slasher(a):
    """A video nasty's box: bone GORY drowned in blood from the top, toxic MATTER on VHS stripes."""
    tilt = "rotate(-4)"
    gs, ms = 1.3, 1.3 * GW / MW
    gx, gy = (VW - GW * gs) / 2 - 4, 36
    mx, my = (VW - MW * ms) / 2 + 4, gy + 100 * gs + 30
    g_at, m_at = place(gx, gy, gs, tilt), place(mx, my, ms, tilt)
    a('<g class="look slasher">')
    # the stripes behind MATTER, as on a tape's box
    bars = [("#ff1f2e", 0, 7), ("#ff7a00", 11, 7), ("#ffd400", 22, 7)]
    a(f'<g transform="translate(0 {f(my + 16)}) rotate(-4 300 0)" mask="url(#gm-ends-m)">')
    for c, y, h in bars:
        a(f'<rect x="-20" y="{y}" width="{VW + 40}" height="{h}" fill="{c}"/>')
    a("</g>")
    a(f'<use href="#gm-gory" transform="translate(7 8) {g_at}" fill="#000" stroke="#000" stroke-width="{f(12 / gs)}" stroke-linejoin="round"/>')
    a(f'<use href="#gm-gory" transform="{g_at}" fill="url(#gm-bone)" stroke="#000" stroke-width="{f(9 / gs)}" stroke-linejoin="round" paint-order="stroke"/>')
    runs = [(11, 78, 7), (40, 16, 5), (72, 30, 6), (104, 58, 7), (135, 15, 5), (165, 40, 6),
            (197, 84, 7), (228, 18, 5), (257, 38, 6), (288, 52, 7), (352, 30, 6)]
    a(f'<g transform="{g_at}" clip-path="url(#gm-clip-gory)"><path d="{cap(0, 363, 0, runs, 13)}" fill="url(#gm-blood)"/></g>')
    # and what ran off the bottom
    a(f'<g transform="{g_at}"><path d="{drips(101, [(11, 17, 8), (197, 14, 7), (312, 11, 6)])}" fill="url(#gm-blood)" stroke="#000" stroke-width="1.5"/></g>')
    a(f'<use href="#gm-matter" transform="translate(6 7) {m_at}" fill="#000" stroke="#000" stroke-width="{f(10 / ms)}" stroke-linejoin="round"/>')
    a(f'<use href="#gm-matter" transform="{m_at}" fill="url(#gm-toxic)" stroke="#000" stroke-width="{f(8 / ms)}" stroke-linejoin="round" paint-order="stroke"/>')
    a(f'<use href="#gm-matter" transform="{m_at}" fill="none" stroke="#f6ffe0" stroke-width="{f(1.4 / ms)}" stroke-linejoin="round" opacity=".7"/>')
    a("</g>")


CSS = (".gm-logo{display:block;width:100%;height:auto}.gm-logo .look{display:none}"
       ".gm-logo.chrome .chrome,.gm-logo.neon .neon,.gm-logo.slasher .slasher{display:inline}")


def svg(look="chrome"):
    s = []
    a = s.append
    a(f'<svg class="gm-logo {look}" viewBox="0 0 {VW} {VH}" role="img" aria-label="Gory Matter">')
    a(f"<style>{CSS}</style>")
    a("<defs>")
    a(f'<path id="gm-gory" d="{GORY}"/>')
    a(f'<path id="gm-matter" d="{MATTER}"/>')
    a('<clipPath id="gm-clip-gory"><use href="#gm-gory"/></clipPath>')
    a(grad("gm-chrome", [(0, "#0d1a4a"), (".22", "#3f7fe0"), (".5", "#d9f4ff"), (".53", "#2a1608"),
                         (".62", "#7a3d14"), (".88", "#f0b35c"), (1, "#fff1c9")]))
    a(grad("gm-hot", [(0, "#fff36b"), (".45", "#ff9a45"), (1, "#ff2f8e")]))
    a(grad("gm-sun", [(0, "#ffe45a"), (".55", "#ff7a3a"), (1, "#ff2f8e")]))
    a(grad("gm-blood", [(0, "#ff2a2a"), (".5", "#c00012"), (1, "#6e000b")]))
    a(grad("gm-bone", [(0, "#fffdf4"), (".55", "#efe4c8"), (1, "#b49c6c")]))
    a(grad("gm-toxic", [(0, "#f2ff7a"), (".5", "#9dff2e"), (1, "#2fa80c")]))
    a('<radialGradient id="gm-fade" cy=".62" r=".5"><stop offset=".6" stop-color="#fff"/><stop offset="1" stop-color="#000"/></radialGradient>')
    a(f'<mask id="gm-fade-m"><rect width="{VW}" height="{VH}" fill="url(#gm-fade)"/></mask>')
    a('<radialGradient id="gm-wall"><stop offset="0" stop-color="#5a1a6e" stop-opacity=".45"/><stop offset="1" stop-color="#5a1a6e" stop-opacity="0"/></radialGradient>')
    a(grad("gm-ends", [(0, "#000"), (".15", "#fff"), (".85", "#fff"), (1, "#000")], 'x1="0" y1="0" x2="1" y2="0"'))
    a(f'<mask id="gm-ends-m" maskUnits="userSpaceOnUse" x="-20" y="-40" width="{VW + 40}" height="80"><rect x="-20" y="-40" width="{VW + 40}" height="80" fill="url(#gm-ends)"/></mask>')
    sun_cy, sun_r = 116, 110
    bands, y, h = [], sun_cy + 6, 3
    while y < sun_cy + sun_r:
        bands.append(f'<rect y="{f(y)}" width="{VW}" height="{f(h)}"/>')
        y += 13
        h += 1.6
    a(f'<mask id="gm-sun-m"><rect width="{VW}" height="{VH}" fill="#fff"/>{"".join(bands)}</mask>')
    a('<filter id="gm-glow" x="-10%" y="-20%" width="120%" height="140%"><feGaussianBlur stdDeviation="4"/></filter>')
    a("</defs>")
    chrome(a)
    neon(a)
    slasher(a)
    a("</svg>")
    return "".join(s)


if __name__ == "__main__":
    args = sys.argv[1:]
    look = args[0] if args and not args[0].startswith("--") else "chrome"
    if "--into" in args:
        path = args[args.index("--into") + 1]
        page = open(path, encoding="utf-8").read()
        i = page.index('<svg class="gm-logo')
        j = page.index("</svg>", i) + len("</svg>")
        open(path, "w", encoding="utf-8").write(page[:i] + svg(look) + page[j:])
    else:
        print(svg(look))
