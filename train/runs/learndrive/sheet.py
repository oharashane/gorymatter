#!/usr/bin/env python3
"""Contact sheets of D-201's road pieces, seen from above, with a driver's runs on them.

    train/.venv/bin/python train/runs/learndrive/sheet.py IN.json OUT.png|OUT.mp4 [--only VEH] [--kinds a,b] [--cols N] [--tile PX] [--speed X]

IN is what `roadgen_pieces` (lab) or `learndrive_baseline` (play) writes: {"pieces": [...], "runs":
[...]}. A still (.png) draws every piece once, with each run's trail; a film (.mp4) draws one tile a
run, every run's car moving at once at X times real time (2 by default). Drawn from the data alone:
the ground's height as shade, the roads' carriageways, kerbs white, the lane line dashed, parked cars
grey, what blocks the road red, the finish green, the car its own footprint in its colour, its trail
coloured by its speed. The caption is the run's own measure, never written by hand.
"""

import argparse
import json
import math
import subprocess
import sys

from PIL import Image, ImageDraw, ImageFont

COLOURS = {"sedan": (70, 150, 255), "bus": (255, 200, 40), "cab": (240, 240, 240),
           "trash": (90, 200, 90), "tow": (255, 120, 60)}
BG = (34, 38, 34)
ROAD = (72, 72, 76)
KERB = (215, 215, 205)
LANE = (240, 210, 80)
FONT = None


def font(size):
    for f in ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
              "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"):
        try:
            return ImageFont.truetype(f, size)
        except OSError:
            pass
    return ImageFont.load_default()


def right_of(u):
    return (-u[1], u[0])


def norm(v):
    l = math.hypot(*v) or 1.0
    return (v[0] / l, v[1] / l)


class View:
    """Piece x, z to tile pixels: north (+z) up, +x to the left as a driver facing +z sees it."""

    def __init__(self, piece, ox, oy, size, runs=()):
        xs, zs = [], []
        for n in piece["nodes"]:
            xs.append(n[0]); zs.append(n[2])
        for k in piece["kerbs"]:
            for p in k:
                xs.append(p[0]); zs.append(p[2])
        for r in runs:
            for f in r["frames"]:
                xs.append(f[1]); zs.append(f[2])
        pad = 6.0
        self.x0, self.x1 = min(xs) - pad, max(xs) + pad
        self.z0, self.z1 = min(zs) - pad, max(zs) + pad
        span = max(self.x1 - self.x0, self.z1 - self.z0)
        self.s = (size - 30) / span
        self.cx, self.cz = (self.x0 + self.x1) / 2, (self.z0 + self.z1) / 2
        self.ox, self.oy, self.size = ox, oy, size

    def __call__(self, x, z):
        return (self.ox + self.size / 2 - (x - self.cx) * self.s,
                self.oy + (self.size + 26) / 2 - (z - self.cz) * self.s)


def rect(view, at, heading_deg, hx, hz):
    h = math.radians(heading_deg)
    f = (math.sin(h), math.cos(h))
    r = right_of(f)
    pts = []
    for a, b in ((1, 1), (1, -1), (-1, -1), (-1, 1)):
        x = at[0] + f[0] * hz * a + r[0] * hx * b
        z = at[1] + f[1] * hz * a + r[1] * hx * b
        pts.append(view(x, z))
    return pts


def draw_piece(d, piece, view, small):
    nodes = piece["nodes"]
    # carriageways: each edge a quad, each node a disc of its widest edge
    widest = {}
    for (a, b), h in zip(piece["edges"], piece["half"]):
        pa, pb = nodes[a], nodes[b]
        u = norm((pb[0] - pa[0], pb[2] - pa[2]))
        r = right_of(u)
        quad = [view(pa[0] + r[0] * h, pa[2] + r[1] * h), view(pb[0] + r[0] * h, pb[2] + r[1] * h),
                view(pb[0] - r[0] * h, pb[2] - r[1] * h), view(pa[0] - r[0] * h, pa[2] - r[1] * h)]
        d.polygon(quad, fill=ROAD)
        for n in (a, b):
            widest[n] = max(widest.get(n, 0), h)
    for n, h in widest.items():
        # (only where the road bends or meets: a disc fills the outside of its turn)
        x, y = view(nodes[n][0], nodes[n][2])
        rr = h * view.s
        d.ellipse([x - rr, y - rr, x + rr, y + rr], fill=ROAD)
    # the middles, faint
    for (a, b) in piece["edges"]:
        d.line([view(nodes[a][0], nodes[a][2]), view(nodes[b][0], nodes[b][2])], fill=(110, 110, 110), width=1)
    # the lane line along the route, dashed
    lane = lane_line(piece)
    dashed(d, [view(p[0], p[1]) for p in lane], LANE, 1 if small else 2)
    for k in piece["kerbs"]:
        d.line([view(p[0], p[2]) for p in k], fill=KERB, width=max(2, int(0.5 * view.s)))
    for c in piece["parked"]:
        d.polygon(rect(view, (c["at"][0], c["at"][2]), c["heading"], c["half"][0], c["half"][2]),
                  fill=(120, 120, 128), outline=(170, 170, 175))
    for c in piece["blocks"]:
        d.polygon(rect(view, (c["at"][0], c["at"][2]), c["heading"], c["half"][0], c["half"][2]),
                  fill=(200, 50, 40), outline=(255, 120, 100))
    if piece.get("kerb_stop"):
        k = piece["kerb_stop"]
        u = k["way"]
        r = right_of(u)
        m = k["mid"]
        c = (m[0] + r[0] * (k["half"] - 1.2), m[2] + r[1] * (k["half"] - 1.2))
        x, y = view(*c)
        d.ellipse([x - 4, y - 4, x + 4, y + 4], outline=(80, 255, 120), width=2)
    if piece["kind"] != "stop":
        f, w = piece["finish"], piece["finish_way"]
        r = right_of(w)
        h = max(piece["half"])
        d.line([view(f[0] - r[0] * h, f[2] - r[1] * h), view(f[0] + r[0] * h, f[2] + r[1] * h)],
               fill=(80, 230, 110), width=2)


def lane_line(piece):
    nodes, route, keep = piece["nodes"], piece["route"], piece["keep"]
    p = [(nodes[i][0], nodes[i][2]) for i in route]
    way = lambda a, b: norm((b[0] - a[0], b[1] - a[1]))
    out = []
    r0 = right_of(way(p[0], p[1]))
    out.append((p[0][0] + r0[0] * keep, p[0][1] + r0[1] * keep))
    for k in range(1, len(p) - 1):
        d1, d2 = way(p[k - 1], p[k]), way(p[k], p[k + 1])
        dot = d1[0] * d2[0] + d1[1] * d2[1]
        r1, r2 = right_of(d1), right_of(d2)
        if dot < -0.9:
            out.append((p[k][0] + (r1[0] + d1[0]) * keep, p[k][1] + (r1[1] + d1[1]) * keep))
            out.append((p[k][0] + (r2[0] + d1[0]) * keep, p[k][1] + (r2[1] + d1[1]) * keep))
        else:
            m = keep / (1 + dot)
            out.append((p[k][0] + (r1[0] + r2[0]) * m, p[k][1] + (r1[1] + r2[1]) * m))
    rl = right_of(way(p[-2], p[-1]))
    out.append((p[-1][0] + rl[0] * keep, p[-1][1] + rl[1] * keep))
    return out


def dashed(d, pts, fill, width, on=6, off=6):
    carry, draw = 0.0, True
    for a, b in zip(pts, pts[1:]):
        l = math.hypot(b[0] - a[0], b[1] - a[1])
        t = 0.0
        while t < l:
            step = min((on if draw else off) - carry, l - t)
            if draw:
                p = (a[0] + (b[0] - a[0]) * t / l, a[1] + (b[1] - a[1]) * t / l)
                q = (a[0] + (b[0] - a[0]) * (t + step) / l, a[1] + (b[1] - a[1]) * (t + step) / l)
                d.line([p, q], fill=fill, width=width)
            t += step
            carry += step
            if carry >= (on if draw else off) - 1e-6:
                carry, draw = 0.0, not draw


def speed_colour(v, most=20.0):
    t = max(0.0, min(1.0, v / most))
    return (int(60 + 195 * t), int(200 - 120 * t), int(255 - 200 * t))


def caption(run):
    r = run["result"]
    ok = r["outcome"]
    return f"{run['vehicle']}  {ok}  {r['secs']:.0f} s  {r['mph']:.0f} mph avg  lane {r['lane_rms']:.2f} m"


def tile_title(piece):
    drawn = {k: v for k, v in piece["drawn"]}
    kind = piece["kind"]
    if kind in ("lane", "slide"):
        t = f"bend r {drawn['radius']:.0f} m, {abs(drawn['angle']):.0f}° {'L' if drawn['angle'] > 0 else 'R'}"
    elif kind == "turn":
        t = f"{'left' if drawn['turn'] > 0 else 'right'} {abs(drawn['turn']):.0f}°, {int(drawn['arms'])} arms"
    elif kind == "round":
        t = "car in lane" if drawn.get("car") else "wreck in lane"
    elif kind == "stop":
        t = "road closed"
    elif kind == "kerb":
        t = f"kerb gap {drawn['gap']:.1f} m"
    else:
        t = "dead end"
    if "grade" in drawn:
        t += f", hills {drawn['grade'] * 100:.1f}%"
    t += f", road {drawn['half'] * 2:.0f} m"
    return f"{piece['name']}: {t}"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("inp")
    ap.add_argument("out")
    ap.add_argument("--only", default="")
    ap.add_argument("--kinds", default="")
    ap.add_argument("--pieces", default="", help="piece names, comma separated")
    ap.add_argument("--cols", type=int, default=4)
    ap.add_argument("--tile", type=int, default=400)
    ap.add_argument("--speed", type=float, default=2.0)
    ap.add_argument("--fps", type=int, default=20)
    ap.add_argument("--title", default="")
    a = ap.parse_args()
    data = json.load(open(a.inp))
    pieces = {p["name"]: p for p in data["pieces"]}
    kinds = set(filter(None, a.kinds.split(",")))
    names = list(filter(None, a.pieces.split(",")))
    runs = [r for r in data["runs"]
            if (not a.only or r["vehicle"] in a.only.split(","))
            and (not kinds or pieces[r["piece"]]["kind"] in kinds)
            and (not names or r["piece"] in names)]
    if names:
        runs.sort(key=lambda r: (names.index(r["piece"]), r["vehicle"]))
    film = a.out.endswith(".mp4")
    if film:
        tiles = [(pieces[r["piece"]], [r]) for r in runs]
    else:
        order = [p for p in data["pieces"] if (not kinds or p["kind"] in kinds) and (not names or p["name"] in names)]
        tiles = [(p, [r for r in runs if r["piece"] == p["name"]]) for p in order]
    n = len(tiles)
    if n == 0:
        sys.exit("nothing to draw")
    cols = min(a.cols, n)
    rows = (n + cols - 1) // cols
    head = 34 if a.title else 0
    W, H = cols * a.tile, rows * a.tile + head
    W += W % 2
    H += H % 2
    small = a.tile < 300
    f_title, f_cap = font(13 if not small else 10), font(13 if not small else 10)
    base = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(base)
    if a.title:
        d.text((10, 8), a.title, fill=(255, 255, 255), font=font(18))
    views = []
    for i, (p, rs) in enumerate(tiles):
        ox, oy = (i % cols) * a.tile, (i // cols) * a.tile + head
        v = View(p, ox, oy, a.tile, rs)
        d.rectangle([ox, oy, ox + a.tile - 1, oy + a.tile - 1], outline=(60, 66, 60))
        draw_piece(d, p, v, small)
        d.text((ox + 6, oy + 4), tile_title(p), fill=(235, 235, 235), font=f_title)
        views.append(v)
    if not film:
        for (p, rs), v in zip(tiles, views):
            for j, r in enumerate(rs):
                trail = [v(f[1], f[2]) for f in r["frames"]]
                if len(trail) > 1:
                    d.line(trail, fill=COLOURS.get(r["vehicle"], (255, 0, 255)), width=2)
                d.text((v.ox + 6, v.oy + a.tile - 18 - 15 * j), caption(r),
                       fill=COLOURS.get(r["vehicle"], (255, 255, 255)), font=f_cap)
        base.save(a.out)
        print(f"sheet: {n} tiles to {a.out}")
        return
    longest = max(r["frames"][-1][0] for _, rs in tiles for r in rs)
    frames = int(longest / a.speed * a.fps) + a.fps * 2
    ff = subprocess.Popen(["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24",
                           "-s", f"{W}x{H}", "-r", str(a.fps), "-i", "-", "-c:v", "libx264",
                           "-pix_fmt", "yuv420p", "-crf", "23", a.out], stdin=subprocess.PIPE)
    for k in range(frames):
        t = k * a.speed / a.fps
        img = base.copy()
        d = ImageDraw.Draw(img)
        for (p, rs), v in zip(tiles, views):
            r = rs[0]
            fr = r["frames"]
            m = 0
            while m + 1 < len(fr) and fr[m + 1][0] <= t:
                m += 1
            for q in range(1, m + 1):
                d.line([v(fr[q - 1][1], fr[q - 1][2]), v(fr[q][1], fr[q][2])], fill=speed_colour(fr[q][4]), width=2)
            f = fr[m]
            col = COLOURS.get(r["vehicle"], (255, 0, 255))
            d.polygon(rect(v, (f[1], f[2]), f[3], r["half"][0], r["half"][1]), fill=col, outline=(0, 0, 0))
            done = t >= fr[-1][0]
            txt = caption(r) if done else f"{r['vehicle']}  {t:.0f} s  {f[4] * 2.23694:.0f} mph"
            d.text((v.ox + 6, v.oy + a.tile - 18), txt, fill=col, font=f_cap)
        ff.stdin.write(img.tobytes())
    ff.stdin.close()
    ff.wait()
    print(f"film: {n} tiles, {frames} frames to {a.out}")


if __name__ == "__main__":
    main()
