"""Contact sheets for the softcar lab (D-202): each run's frames (softcar.rs writes them with
SOFTCAR_FILM=1 into train/runs/softcar/frames/) drawn as boxes and triangles from a fixed
three-quarter view, twelve frames to a sheet, into train/runs/softcar/sheets/.

  python3 crates/play/src/tests/softcar/sheet.py [NAME ...]   (all frames if none)
  python3 crates/play/src/tests/softcar/sheet.py --compare SCENE EXP,EXP,...  (one row each)

A drawing of the physics' own bodies, flat shaded, not the game's page: every box is a body
(the chassis, each panel, a wheel drawn as a box), every triangle a sheet's or a beam car's.
"""
import json, math, pathlib, sys
from PIL import Image, ImageDraw, ImageFont

ROOT = pathlib.Path(__file__).resolve().parents[5]
FRAMES = ROOT / "train/runs/softcar/frames"
SHEETS = ROOT / "train/runs/softcar/sheets"

COLOURS = {
    "maroon": (150, 40, 52), "dark": (60, 60, 66), "black": (28, 28, 30), "steel": (150, 175, 195),
    "tyre": (20, 20, 20), "olive": (110, 120, 60), "red": (190, 40, 30), "white": (220, 220, 220),
    "grey": (130, 130, 130), "yellow": (200, 170, 40), "blue": (50, 80, 170), "green": (60, 130, 60),
    "orange": (210, 120, 40), "brown": (110, 75, 45), "chrome": (190, 190, 200),
}
STATIC = (175, 170, 160)
PICK = [0, 1, 2, 3, 4, 5, 6, 8, 10, 15, 25, -1]
W, H = 420, 300
SCALE = 62.0


def quat_rot(q, v):
    x, y, z, w = q
    vx, vy, vz = v
    # v' = v + 2w(q x v) + 2 q x (q x v)
    cx, cy, cz = y * vz - z * vy, z * vx - x * vz, x * vy - y * vx
    cx2, cy2, cz2 = y * cz - z * cy, z * cx - x * cz, x * cy - y * cx
    return (vx + 2 * (w * cx + cx2), vy + 2 * (w * cy + cy2), vz + 2 * (w * cz + cz2))


def box_faces(p, q, h):
    corners = []
    for k in range(8):
        c = (h[0] if k & 1 else -h[0], h[1] if k & 2 else -h[1], h[2] if k & 4 else -h[2])
        r = quat_rot(q, c)
        corners.append((p[0] + r[0], p[1] + r[1], p[2] + r[2]))
    quads = [(0, 2, 6, 4), (1, 5, 7, 3), (0, 4, 5, 1), (2, 3, 7, 6), (0, 1, 3, 2), (4, 6, 7, 5)]
    return [[corners[i] for i in f] for f in quads]


def camera(az, el):
    a, e = math.radians(az), math.radians(el)
    # the eye's way (from the target toward the eye), its right and up
    fwd = (math.sin(a) * math.cos(e), math.sin(e), math.cos(a) * math.cos(e))
    right = (math.cos(a), 0.0, -math.sin(a))
    up = (fwd[1] * right[2] - fwd[2] * right[1], fwd[2] * right[0] - fwd[0] * right[2],
          fwd[0] * right[1] - fwd[1] * right[0])
    return fwd, right, up


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


LIGHT = (0.4, 0.8, 0.45)


def draw(frame, target, cam, label, font):
    fwd, right, up = cam
    img = Image.new("RGB", (W, H), (238, 236, 230))
    d = ImageDraw.Draw(img)
    proj = lambda v: (W / 2 + dot(sub(v, target), right) * SCALE, H * 0.58 - dot(sub(v, target), up) * SCALE)
    depth = lambda v: dot(sub(v, target), fwd)
    # the floor's grid, every metre, about the target
    gy = 0.0
    cx, cz = round(target[0]), round(target[2])
    for k in range(-6, 7):
        for a, b in (((cx + k, gy, cz - 6), (cx + k, gy, cz + 6)), ((cx - 6, gy, cz + k), (cx + 6, gy, cz + k))):
            d.line([proj(a), proj(b)], fill=(215, 212, 205))
    polys = []
    for s in frame["statics"]:
        p, h = s[:3], s[3:6]
        for f in box_faces(p, (0, 0, 0, 1), h):
            polys.append((f, STATIC))
    for b in frame["boxes"]:
        p, q, h, col = b[:3], b[3:7], b[7:10], b[10]
        for f in box_faces(p, q, h):
            polys.append((f, COLOURS.get(col, (128, 128, 128))))
    for t in frame["tris"]:
        f = [t[0:3], t[3:6], t[6:9]]
        polys.append((f, COLOURS.get(t[9], (128, 128, 128))))
    shaded = []
    for f, col in polys:
        n = cross(sub(f[1], f[0]), sub(f[2], f[0]))
        ln = math.sqrt(dot(n, n)) or 1.0
        n = (n[0] / ln, n[1] / ln, n[2] / ln)
        facing = dot(n, fwd)
        if len(f) == 4 and facing < 0:
            continue  # a box's back face
        lit = abs(dot(n, LIGHT)) * 0.6 + 0.4
        c = tuple(min(255, int(x * lit)) for x in col)
        shaded.append((sum(depth(v) for v in f) / len(f), f, c))
    shaded.sort(key=lambda s: s[0])
    for _, f, c in shaded:
        d.polygon([proj(v) for v in f], fill=c, outline=tuple(max(0, x - 40) for x in c))
    d.text((6, 4), label, fill=(20, 20, 20), font=font)
    return img


def view(name):
    """Where each scene is seen from: a door hit from above its front, a tail hit from behind, a
    roof drop and a roll low from the side (so the roof is seen), the rest from the front quarter.
    SHEET_VIEW=top looks down from above the front, SHEET_VIEW=low from a low front quarter (D-202's
    mesh sedan)."""
    import os
    v = os.environ.get("SHEET_VIEW")
    if v == "top":
        return 30.0, 62.0
    if v == "low":
        return 35.0, 9.0
    if "side" in name:
        return 15.0, 55.0
    if "tail" in name:
        return 160.0, 28.0
    if "drop" in name or "roll" in name:
        return 80.0, 8.0
    return 35.0, 28.0


def sheet(path):
    frames = [json.loads(l) for l in path.read_text().splitlines() if l.strip()]
    name = path.stem
    # (from the struck side for a door hit, from behind for a tail hit, from the front quarter else)
    az, el = view(name)
    cam = camera(az, el)
    first = frames[0]["centre"]
    target = (first[0], 0.6, first[2])
    try:
        font = ImageFont.truetype("DejaVuSans.ttf", 15)
    except OSError:
        font = ImageFont.load_default()
    picks = []
    for k in PICK:
        i = k if k >= 0 else len(frames) - 1
        if i < len(frames) and i not in picks:
            picks.append(i)
    cells = []
    for i in picks:
        f = frames[i]
        c = f["centre"]
        # (the view follows the car along the floor, so it stays in the cell)
        tgt = (c[0], 0.6, c[2]) if i == len(frames) - 1 or any(k in name for k in ("roll", "scrape", "side")) else target
        label = f"{name}  t = {f['t'] * 0.1:.1f} s" if i < len(frames) - 1 else f"{name}  settled"
        cells.append(draw(f, tgt, cam, label, font))
    cols = 4
    rows = (len(cells) + cols - 1) // cols
    out = Image.new("RGB", (cols * W, rows * H), (255, 255, 255))
    for k, c in enumerate(cells):
        out.paste(c, ((k % cols) * W, (k // cols) * H))
    SHEETS.mkdir(parents=True, exist_ok=True)
    out.save(SHEETS / f"{name}.png")
    return SHEETS / f"{name}.png"


def compare(scene, exps, picks=(0, 2, 4, 6, 10, -1)):
    """One sheet for a scene: each experiment a row of frames at the same times."""
    try:
        font = ImageFont.truetype("DejaVuSans.ttf", 15)
    except OSError:
        font = ImageFont.load_default()
    rows = []
    for e in exps:
        path = FRAMES / f"{e}-{scene}.jsonl"
        if not path.exists():
            continue
        frames = [json.loads(l) for l in path.read_text().splitlines() if l.strip()]
        name = path.stem
        az, el = view(name)
        cam = camera(az, el)
        first = frames[0]["centre"]
        target = (first[0], 0.6, first[2])
        row = []
        for k in picks:
            i = k if k >= 0 else len(frames) - 1
            i = min(i, len(frames) - 1)
            f = frames[i]
            c = f["centre"]
            # (followed where it moves on, and always once settled: a car rolls back off a post)
            tgt = (c[0], 0.6, c[2]) if k < 0 or any(x in name for x in ("roll", "scrape", "side")) else target
            label = f"{e}  {scene}  " + (f"t = {f['t'] * 0.1:.1f} s" if k >= 0 else "settled")
            row.append(draw(f, tgt, cam, label, font))
        rows.append(row)
    out = Image.new("RGB", (len(picks) * W, len(rows) * H), (255, 255, 255))
    for r, row in enumerate(rows):
        for c, img in enumerate(row):
            out.paste(img, (c * W, r * H))
    SHEETS.mkdir(parents=True, exist_ok=True)
    import os
    dest = SHEETS / f"compare-{scene}{'-' + os.environ['SHEET_VIEW'] if os.environ.get('SHEET_VIEW') else ''}.png"
    out.save(dest)
    return dest


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "--compare":
        print(compare(sys.argv[2], sys.argv[3].split(",")))
        sys.exit(0)
    names = sys.argv[1:]
    paths = [FRAMES / f"{n}.jsonl" for n in names] if names else sorted(FRAMES.glob("*.jsonl"))
    for p in paths:
        print(sheet(p))
