"""D-202 stage A: sprung bumpers on every car with a bumper, written into the vehicle files.

A bumper springs back from a knock (a slide held by a motor, as a gas strut: `slide`, `SPRING`
travel at its force, running back out at `SPEED`), and past its stop crushes and stays crushed
(`crush`, held between crushes: `crush_held`). Its spring's force follows the car's mass: `MARGIN`
times what stops it within its travel from its own speed (`STOP_MPH`, each car's, 7 mph unless
set: the owner, 2026-11-21, the speeds are ballpark targets and each car may have its own, a mini
softer, a van or a police car stiffer), so a heavier car's bumper is stiffer as its weight is.
Each bumper's comment says the speed it was sized to and the speed it stops the car from within
its travel. Past its stop it crushes at its file's own crush,
as it did, over what is left of its travel, so harder crashes crumple as they did; one with no
crush is given one of `NEW_TRAVEL` at `CRUSH_PER_KG`. Its mount holds
at least a quarter more than its crush once the game's tune has made it half again as strong
(`PANELS_HOLD`), so it crushes rather than tearing off at its stop.

Left out: the rally car and the track car (the owner, 2026-11-20, of the track car: "if changing
the track car makes it less stable then no"), the monster truck (its bumpers are tubes it crushes
cars with, never crushed), the roadster and the road cop (their low noses meet the loop's ramp
with the bumper: sprung this stiff, the jolt threw the roadster's driver out going in at 60 km/h,
play's `the_standing_roadster_comes_round_the_loop_on_its_fans`), the v2 jeep (its bonnet is a soft-body
sheet whose fold the bars hold at 19 mph and its windscreen folds down when its latch is knocked:
sprung, its sheet lay flat after a 19 mph wall unless the spring was weaker than 10 mph needs, and a
10 mph post knocked its screen down), and everything with no bumper panel (bikes, the tuk tuk, the cyber
trucks, the works machines, the trailers).

  python3 crates/play/src/tests/softcar/bumpers.py [DIR [SCALE]]   (writes DIR/*.toml, vehicles/
  if none, once; SCALE times the forces, for a trial)
"""
import pathlib, re, sys, tomllib

ROOT = pathlib.Path(__file__).resolve().parents[5]
VEH = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "vehicles"
SCALE = float(sys.argv[2]) if len(sys.argv) > 2 else 1.0
SPRING = float(__import__("os").environ.get("BUMPER_TRAVEL", 0.20))
SPEED = 0.15
# (each car's speed its bumpers are sized to, mph; 7 unless set here)
STOP_MPH = {}
STOP_DEFAULT = 7.0
# (1.8 over what stops it at 7 mph: at 1.1 a 10 mph post bottomed it and the car crushed 23-26 cm
# as master's did, at 1.4 still 20-24; at 1.8 the bumper came back whole from 10 mph, the bonnet or
# grille behind it kept 7-19 cm; at 2.2 a little less kept and the car came back off faster)
MARGIN = float(__import__("os").environ.get("BUMPER_MARGIN", 1.8))
# (it holds with all its force from the start, gmat's BUMPER_FIRST)
BUMPER_MEAN = 1.0


def spring_per_kg(car):
    return MARGIN * (STOP_MPH.get(car, STOP_DEFAULT) * 0.44704) ** 2 / (2.0 * SPRING * BUMPER_MEAN)


CRUSH_PER_KG = 80000.0 / 1227.0
NEW_TRAVEL = 0.15
TOUGH_STROKE = 0.10
PANELS_HOLD = 1.5
# (a bumper this share of its car's mass at least: a light bumper between what it meets and its heavy
# car took the solver past one tick to stop it, and the car came back off a post faster; at 60 kg on
# the sedan, 5%, a 10 mph post kept 3 cm and it came back off at master's speed or slower)
BUMPER_SHARE = 0.0
# (the other version, 48c71e2: 10 cm sized to 10 mph, each bumper 5% of its car's mass; this one
# 20 cm sized to 7 mph with room over, on the bumpers' own masses)
LEFT_OUT = {"rally", "trackcar", "monster", "roadster", "roadcop", "jeep2"}
# (and, for now, all but the everyday cars: the trucks, the bus, the limo, the dually, the lowrider
# and the jeep, whose tuned scenes the moved mass and the new mounts parted from master's: the dually
# plowing its street, the limo's riders and its corner, the trash truck's rounds, a loose wheel)
LEFT_OUT |= {"bus", "dump", "tow", "trash", "loader", "semi", "dually", "limo", "limo_rear",
             "lowrider", "jeep"}
# (and the pickup in this version: its tough bumper, 270 kN, sprung over 10 cm or 5 on its own 50 kg,
# struck its stop within the first tick of a 31 mph wall and the jolt tore its lamps off, which
# play's `the_pickup_takes_a_wall` holds on; master's crush and the heavier bumper kept them)
LEFT_OUT |= {"pickup"}


def rnd(x):
    return round(x / 500.0) * 500.0


def mass_of(f):
    return f["chassis"]["mass"] + sum(p.get("mass", 0) for p in f.get("panel", []))


def edit(path):
    text = path.read_text()
    f = tomllib.loads(text)
    name = path.stem
    if name in LEFT_OUT or "slide = { axis = [0.0, 0.0, 1.0], limits = [" in text and "sprung bumper" in text:
        return None
    m = mass_of(f)
    done = []
    blocks = re.split(r"(?m)^(?=\[\[)", text)
    for i, b in enumerate(blocks):
        mid = re.search(r'(?m)^id = "(front_bumper|rear_bumper)"\s*$', b)
        if not mid or not b.startswith("[[panel]]"):
            continue
        p = next(p for p in f["panel"] if p["id"] == mid.group(1))
        front = p["at"][2] >= 0.0
        travel, own = (p["crush"] if "crush" in p else (NEW_TRAVEL, 0.0))
        # (no softer than its own crush: a tough bumper, the pickup's 270 kN, gave way sooner sprung
        # than it crushed before, and its lamps met a 31 mph wall)
        spring = max(rnd(spring_per_kg(path.stem) * m * SCALE), own)
        # (a tough bumper, its own crush stiffer than the spring would be, springs over half the
        # travel: the pickup's lamps, 18 cm behind its bumper, met a 31 mph wall over 20 cm)
        stroke = SPRING if spring > own else min(SPRING, TOUGH_STROKE)
        # (its whole stroke as it was: the spring's travel first, the crush's after it; the
        # pickup's lamps, 18 cm behind its bumper, met a 31 mph wall when the crush came on top)
        travel = round(max(travel - stroke, 0.05), 3)
        crush = own if own else rnd(CRUSH_PER_KG * m * SCALE)
        lines = b.rstrip("\n").split("\n")
        lines = [l for l in lines if not re.match(r"^crush = ", l)]
        breaks = p["breaks"]
        holds = rnd(crush / PANELS_HOLD * 1.25)
        if breaks * PANELS_HOLD < crush * 1.25:
            lines = [f"breaks = {holds:.0f}" if re.match(r"^breaks = ", l) else l for l in lines]
        limits = f"[-{stroke}, 0.0]" if front else f"[0.0, {stroke}]"
        add = [
            f"crush = [{travel}, {crush:.0f}]",
            "crush_held = true",
            f"slide = {{ axis = [0.0, 0.0, 1.0], limits = {limits}, motor = {{ force = {spring:.0f}, speed = {SPEED} }} }}",
        ]
        # (the speed it stops the car from within its stroke, mph)
        holds_mph = (2.0 * spring * BUMPER_MEAN * stroke / m) ** 0.5 / 0.44704
        sized = STOP_MPH.get(path.stem, STOP_DEFAULT)
        note = (f"# (a sprung bumper, D-202, sized to {sized:g} mph, stopping the car from {holds_mph:.1f} within its stroke: "
                f"back out from a knock at {spring / 1000:.1f} kN over {stroke * 100:.0f} cm, "
                f"then crushing at {crush / 1000:.0f} kN" + (f", its own crush {own / 1000:.0f} kN before" if own else ", it had no crush")
            + (f"; held to {holds / 1000:.1f} kN, {breaks / 1000:.0f} before)" if breaks * PANELS_HOLD < crush * 1.25 else ")"))
        # after the `id` line's block of keys, before a trailing comment block if any
        at = next((k for k, l in enumerate(lines) if l.startswith("colour")), len(lines))
        lines[at:at] = [note] + add
        trailing = "\n\n" if b.endswith("\n\n") else "\n"
        blocks[i] = "\n".join(lines) + trailing
        done.append((p["id"], spring, crush, own, travel))
    if not done:
        return None
    text = "".join(blocks)
    # (each bumper at least `BUMPER_SHARE` of the car's mass, what it gains taken from the chassis
    # and the chassis's centre of mass moved so the car's stays where it was)
    gained, moment = 0.0, 0.0
    for pid in [d[0] for d in done]:
        p = next(q for q in f["panel"] if q["id"] == pid)
        want = round(max(p["mass"], BUMPER_SHARE * m))
        if want > p["mass"]:
            i = text.index(f'id = "{pid}"')
            j = text.index("\nmass = ", i)
            k = text.index("\n", j + 1)
            text = text[:j] + f"\nmass = {want}" + text[k:]
            gained += want - p["mass"]
            moment += (want - p["mass"]) * p["at"][2]
    if gained:
        ch = f["chassis"]
        new = ch["mass"] - gained
        com = list(ch.get("centre_of_mass", [0.0, 0.0, 0.0]))
        com[2] = (com[2] * ch["mass"] - moment) / new
        text = re.sub(r"(?m)^mass = [\d.]+(\s*(#.*)?)$", f"mass = {new:g}\\1", text, count=1)
        if "centre_of_mass" in ch:
            text = re.sub(r"(?m)^centre_of_mass = \[[^\]]*\]", f"centre_of_mass = [{com[0]}, {com[1]}, {com[2]:.6f}]", text, count=1)
        else:
            text = text.replace("[chassis]\n", f"[chassis]\ncentre_of_mass = [0, 0, {com[2]:.6f}]\n", 1)
    path.write_text(text)
    return m, done


if __name__ == "__main__":
    for path in sorted(VEH.glob("*.toml")):
        r = edit(path)
        if r:
            m, done = r
            print(f"{path.stem:10} {m:7.0f} kg  " + "; ".join(
                f"{i}: spring {s / 1000:.1f} kN, crush {c / 1000:.0f} kN (was {o / 1000:.0f}), travel {t}" for i, s, c, o, t in done))
