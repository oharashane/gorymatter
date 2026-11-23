"""The softcar lab's sedans (D-202): each experiment a copy of vehicles/sedan.toml changed here,
so what an experiment is reads as a few lines and the files are made again by
`python3 crates/play/src/tests/softcar/make.py`. None is in the game: the game reads vehicles/.

  bumpers  today's sedan with bumpers that spring back (a slide held by a motor, as a gas strut),
           on carriers that crush and stay crushed behind them
  frame    bumpers, and a cabin that is a frame: six pillars (a B pillar added) on plastic joints
           at their feet, the roof on plastic joints at their tops, the glass bonded to the
           pillars and breaking when the frame twists, doors and sides on carriers that give
           inward and stay in
  pieces   frame, cut into smaller pieces: the roof in two halves on a fold, each door and each
           side in two on a plastic fold
  skin     today's sedan with soft-body sheets over its roof and bonnet, for looks only
  cage     bumpers, and the cabin's shell (roof, pillars, doors, sides, glass) taken off: a beam
           frame in its place, stepped by the beam cars' own solver with its feet held to the
           chassis (softcar.rs's Cage), its mass the shell's
"""
import copy, pathlib, tomllib

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[4]
BASE = tomllib.loads((ROOT / "vehicles/sedan.toml").read_text())

# the numbers each experiment is made with
BUMPER = {"travel": 0.08, "force": 40000.0, "speed": 0.15}
# (what the bumper crushes, past its spring's stop: it was a lighter carrier behind it, 10 kg on
# its own slider, whose friction the solver's corrections of position slid past)
CRUSH_F = {"travel": 0.30, "force": 80000.0}
CRUSH_R = {"travel": 0.25, "force": 70000.0}
PILLAR = {"bends": 3500.0, "breaks": 40000.0}
ROOF_J = {"bends": 3000.0, "breaks": 30000.0}
GLASS_J = 4500.0
DOOR_IN = {"travel": 0.22, "force": 30000.0}
FOLD = {"bends": 1500.0, "breaks": 25000.0}


def panel(f, pid):
    return next(p for p in f["panel"] if p["id"] == pid)


def insert_before(f, pid, new):
    i = next(k for k, p in enumerate(f["panel"]) if p["id"] == pid)
    f["panel"][i:i] = new if isinstance(new, list) else [new]


def bumpers(f):
    """Bumpers that spring back from a knock (a slide held by a motor, as a gas strut: it gives
    at its force and runs back out), and past its stop crush and stay crushed (its crush)."""
    for bid, way, crush in [("front_bumper", -1.0, CRUSH_F), ("rear_bumper", 1.0, CRUSH_R)]:
        b = panel(f, bid)
        b["crush"] = [crush["travel"], crush["force"]]
        b["crush_held"] = True
        b["slide"] = {
            "axis": [0.0, 0.0, 1.0],
            "limits": [-BUMPER["travel"], 0.0] if way < 0 else [0.0, BUMPER["travel"]],
            "motor": {"force": BUMPER["force"], "speed": BUMPER["speed"]},
        }


def tilted_ends(p):
    """A pillar's foot and top in the chassis frame (its long way along its turned y)."""
    import math
    a = math.radians(p.get("tilt", [0, 0, 0])[0])
    h = p["size"][1] / 2
    dy, dz = math.cos(a) * h, math.sin(a) * h
    x, y, z = p["at"]
    return [x, y - dy, z - dz], [x, y + dy, z + dz]


def frame(f):
    bumpers(f)
    # a B pillar each side, from the sides behind the doors (4 kg from each)
    for side, x in (("l", 0.79), ("r", -0.79)):
        panel(f, "side_" + side)["mass"] -= 4.0
        insert_before(f, "roof", {
            "id": "pillar_b" + side, "at": [x, 0.55, 0.06], "size": [0.06, 0.5, 0.08],
            "mass": 4.0, "breaks": PILLAR["breaks"], "colour": "black",
        })
    pillars = ["pillar_fl", "pillar_fr", "pillar_bl", "pillar_br", "pillar_rl", "pillar_rr"]
    tops = {}
    for pid in pillars:
        p = panel(f, pid)
        foot, top = tilted_ends(p)
        tops[pid] = top
        p["breaks"] = PILLAR["breaks"]
        p["bend"] = {"at": foot, "limits": [30.0, 30.0, 10.0], "bends": PILLAR["bends"]}
    roof = panel(f, "roof")
    roof.pop("seam", None)
    roof["breaks"] = ROOF_J["breaks"]
    roof["on"] = "pillar_fl"
    roof["bend"] = {"at": tops["pillar_fl"], "limits": [30.0, 30.0, 10.0], "bends": ROOF_J["bends"]}
    roof["joints"] = [
        {"to": pid, "at": tops[pid], "limits": [30.0, 30.0, 10.0],
         "bends": ROOF_J["bends"], "breaks": ROOF_J["breaks"]}
        for pid in pillars[1:]
    ]
    # the glass bonded to its pillars: on the left one, joined to the right one, breaking when
    # the frame twists it
    for gid, left, right in (("windscreen", "pillar_fl", "pillar_fr"),
                             ("rear_windscreen", "pillar_rl", "pillar_rr")):
        g = panel(f, gid)
        g["on"] = left
        g["joints"] = [{"to": right, "at": [-0.74, g["at"][1], g["at"][2]],
                        "limits": [1.0, 1.0, 1.0], "bends": 1.0e6, "breaks": GLASS_J}]
    # the glass must come after the pillars it is on: move both behind the roof
    for gid in ("windscreen", "rear_windscreen"):
        g = panel(f, gid)
        f["panel"].remove(g)
        insert_before(f, "seat_l", g)
    # doors and sides on carriers that give inward
    for side, x, way in (("l", 0.80, -1.0), ("r", -0.80, 1.0)):
        for pid, length in (("door_" + side, 1.0), ("side_" + side, 1.15)):
            p = panel(f, pid)
            carrier = {
                "id": pid + "_carrier", "at": [x, 0.07, p["at"][2]],
                "size": [0.02, 0.4, length], "mass": 3.0, "breaks": 60000.0,
                "crush": [DOOR_IN["travel"], DOOR_IN["force"]], "crush_way": [way, 0.0, 0.0],
                "crush_held": True,
                "colour": "dark",
            }
            p["mass"] -= 3.0
            p["on"] = carrier["id"]
            insert_before(f, pid, carrier)


def pieces(f):
    frame(f)
    # the roof in two halves on a fold over the B pillars
    roof = panel(f, "roof")
    z0, z1 = roof["at"][2] - roof["size"][2] / 2, roof["at"][2] + roof["size"][2] / 2
    mid = 0.06
    front = copy.deepcopy(roof)
    front["id"] = "roof"
    front["at"] = [0.0, roof["at"][1], (mid + z1) / 2]
    front["size"] = [roof["size"][0], roof["size"][1], z1 - mid]
    front["mass"] = roof["mass"] * (z1 - mid) / (z1 - z0)
    front["joints"] = [j for j in roof["joints"] if j["to"] in ("pillar_fr", "pillar_bl", "pillar_br")]
    rear = copy.deepcopy(roof)
    rear["id"] = "roof_rear"
    rear["on"] = "pillar_rl"
    rear["at"] = [0.0, roof["at"][1], (z0 + mid) / 2]
    rear["size"] = [roof["size"][0], roof["size"][1], mid - z0]
    rear["mass"] = roof["mass"] - front["mass"]
    rl = next(j for j in roof["joints"] if j["to"] == "pillar_rl")
    rear["bend"] = {"at": rl["at"], "limits": [30.0, 30.0, 10.0], "bends": ROOF_J["bends"]}
    rear["joints"] = [j for j in roof["joints"] if j["to"] in ("pillar_rr", "pillar_bl", "pillar_br")]
    rear["joints"].append({"to": "roof", "at": [0.0, roof["at"][1] + 0.03, mid],
                           "limits": [10.0, 30.0, 10.0], "bends": FOLD["bends"], "breaks": FOLD["breaks"]})
    i = f["panel"].index(roof)
    f["panel"][i:i + 1] = [front, rear]
    # each door and each side in two, the back half on a plastic fold at the middle
    for pid in ("door_l", "door_r", "side_l", "side_r"):
        p = panel(f, pid)
        za, zb = p["at"][2] - p["size"][2] / 2, p["at"][2] + p["size"][2] / 2
        zm = (za + zb) / 2
        back = copy.deepcopy(p)
        for k in ("hinge", "crush", "crush_way", "crush_held"):
            back.pop(k, None)
        back["id"] = pid + "_back"
        back["on"] = pid
        back["at"] = [p["at"][0], p["at"][1], (za + zm) / 2]
        back["size"] = [p["size"][0], p["size"][1], zm - za]
        back["mass"] = p["mass"] / 2
        back["breaks"] = FOLD["breaks"]
        back["bend"] = {"at": [p["at"][0], p["at"][1], zm], "limits": [5.0, 5.0, 30.0], "bends": FOLD["bends"]}
        p["at"] = [p["at"][0], p["at"][1], (zm + zb) / 2]
        p["size"] = [p["size"][0], p["size"][1], zb - zm]
        p["mass"] = p["mass"] / 2
        i = f["panel"].index(p)
        f["panel"].insert(i + 1, back)
        # (the glass on a door or side stays on its front half)


def skin(f):
    panel(f, "roof")["mass"] -= 3.0
    f["sheet"] = [
        {"id": "roof_skin", "x": [-0.76, 0.76], "z": [-1.0, 0.64], "y": 0.875, "crown": [0.02, 0.01],
         "points": [8, 10], "mass": 3.0, "back": "roof", "front": "roof", "bend": 0.0002,
         "colour": "maroon"},
        {"id": "bonnet_skin", "x": [-0.79, 0.79], "z": [0.96, 2.04], "y": 0.37, "crown": [0.03, 0.0],
         "points": [8, 7], "mass": 3.0, "back": "chassis", "front": "grille", "bend": 0.0002,
         "colour": "maroon"},
    ]


SHELL = ["side_l", "side_r", "door_l", "door_r", "windscreen", "rear_windscreen", "pillar_fl",
         "pillar_fr", "pillar_rl", "pillar_rr", "roof", "windscreen_fl", "windscreen_fr",
         "windscreen_rl", "windscreen_rr"]


def cage(f):
    bumpers(f)
    gone = sum(p["mass"] for p in f["panel"] if p["id"] in SHELL)
    f["panel"] = [p for p in f["panel"] if p["id"] not in SHELL]
    f["about"] = f"softcar lab: the shell's {float(gone):.0f} kg is the beam frame's"


# ---- a small TOML writer for these files ----
def val(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, (int, float)):
        return repr(float(v)) if isinstance(v, float) else str(v)
    if isinstance(v, str):
        return '"' + v.replace('"', '\\"') + '"'
    if isinstance(v, list):
        return "[" + ", ".join(val(x) for x in v) + "]"
    if isinstance(v, dict):
        return "{ " + ", ".join(f"{k} = {val(x)}" for k, x in v.items()) + " }"
    raise TypeError(v)


def write(f, name, note):
    import textwrap
    out = ["# " + l for l in textwrap.wrap(f"softcar lab (D-202), {name}: {note}", 96)] + ["# Made by make.py from vehicles/sedan.toml; not in the game.", ""]
    for k, v in f.items():
        if not isinstance(v, (dict, list)) or (isinstance(v, list) and v and not isinstance(v[0], dict)):
            out.append(f"{k} = {val(v)}")
    for k, v in f.items():
        if isinstance(v, dict):
            out.append(f"\n[{k}]")
            out += [f"{a} = {val(b)}" for a, b in v.items()]
    for k, v in f.items():
        if isinstance(v, list) and v and isinstance(v[0], dict):
            for item in v:
                out.append(f"\n[[{k}]]")
                out += [f"{a} = {val(b)}" for a, b in item.items()]
    (HERE / f"sedan-{name}.toml").write_text("\n".join(out) + "\n")


for name, fn in (("bumpers", bumpers), ("frame", frame), ("pieces", pieces), ("skin", skin),
                 ("cage", cage)):
    f = copy.deepcopy(BASE)
    fn(f)
    write(f, name, " ".join((fn.__doc__ or name).split()))
print("made", [p.name for p in sorted(HERE.glob("sedan-*.toml"))])
