"""The softcar lab's lines (SOFTCAR ... from softcar.rs) as short tables: for each experiment the
speed each stage first shows into the post (bumper gives, a dent stays, the cabin bends, parts
come off), the worst lasting damage of the slow hits and whether it still drives, and the hard
hits' cabin numbers.

  python3 crates/play/src/tests/softcar/summary.py FILE [FILE ...]
"""
import re, sys

lines = []
for path in sys.argv[1:]:
    for l in open(path):
        if l.startswith("SOFTCAR ") and not l.startswith("SOFTCAR HANDLING") and not l.startswith("SOFTCAR COST"):
            lines.append(l.strip())


def cm(field, l):
    m = re.search(field + r" (\d+) cm", l)
    return int(m.group(1)) if m else 0


runs = {}
for l in lines:
    parts = [p.strip() for p in l.split("|")]
    exp, scene = parts[0].split()[1], parts[1]
    off = re.search(r"off \[([^\]]*)\]", l).group(1).split()
    off = [o for o in off if not re.match(r"^\d+$", o) and o not in ("frame", "beams", "torn")]
    torn = sum(int(n) for n in re.findall(r"(\d+) (?:frame )?beams torn", l))
    r = {
        "bumper": cm("bumper in", l),
        "crumple": cm("crumple", l),
        "nose": cm(r"nose", l),
        "cabin": cm(r"cabin", l),
        "tail": cm(r"tail", l),
        "head": cm(r"headroom -", l),
        "door": cm(r"door in", l),
        "off": off,
        "torn": torn,
        "died": "DIED" in l,
        "glass": "glass broke true" in l,
        "backed": float(re.search(r"backed ([\d.]+) m", l).group(1)),
        "turned": float(re.search(r"turning (-?[\d.]+) deg", l).group(1)),
        "tilt": float(re.search(r"tilted (\d+) deg", l).group(1)) if "tilted" in l else 0.0,
        "driver_g": float(re.search(r"driver (\d+) g", l).group(1)),
    }
    runs.setdefault(exp, {})[scene] = r

ORDER = ["today", "bumpers", "frame", "pieces", "skin", "cage", "cage_soft", "cage_hard", "jeep4", "jeep3"]
posts = [3, 5, 10, 20, 30, 40]


def first(exp, test):
    for v in posts:
        r = runs.get(exp, {}).get(f"post {v} mph")
        if r and test(r):
            return f"{v}"
    return "-"


print("STAGES into a post, the first speed (mph) each shows | bumper gave 1 cm | a dent stayed 2 cm | cabin bent 2 cm | a part off (not glass, lamps)")
for e in ORDER:
    if e not in runs:
        continue
    print(
        f"  {e:8} | {first(e, lambda r: r['bumper'] >= 1 or r['nose'] >= 1):>3} | "
        f"{first(e, lambda r: max(r['crumple'], r['nose']) >= 2):>3} | "
        f"{first(e, lambda r: r['cabin'] >= 2):>3} | "
        f"{first(e, lambda r: any(not o.startswith(('windscreen', 'rear_windscreen', 'headlight')) for o in r['off']) or r['torn'] > 0):>3}"
    )

slow = ["post 3 mph", "post 5 mph", "post 10 mph", "tail into post 2 mph", "into a car's tail 3 mph",
        "into a car's tail 5 mph", "into a car's tail 10 mph", "struck in the door 5 mph", "scrape 15 mph"]
print("\nSLOW HITS: lasting damage (cm: front crush / nose / cabin / tail), what came off; backed or driven off 3 s after (m, degrees turned)")
for e in ORDER:
    if e not in runs:
        continue
    cells = []
    for sc in slow:
        r = runs[e].get(sc)
        if not r:
            continue
        cells.append(f"{sc.replace('into a car' + chr(39) + 's tail', 'car tail').replace('struck in the door', 'door hit')}: "
                     f"{r['crumple']}/{r['nose']}/{r['cabin']}/{r['tail']}"
                     f"{' off ' + ','.join(r['off']) if r['off'] else ''}{' torn ' + str(r['torn']) if r['torn'] else ''}"
                     f" ({r['backed']:.1f} m, {r['turned']:.1f}°)")
    print(f"  {e}:\n    " + "\n    ".join(cells))

hard = ["post 20 mph", "post 30 mph", "post 40 mph", "struck in the door 30 mph", "roll 30 mph", "roof drop 1.5 m"]
print("\nHARD HITS: front crush / nose / cabin / tail (cm), headroom lost, door in (cm), driver g, died, glass, off")
for e in ORDER:
    if e not in runs:
        continue
    print(f"  {e}:")
    for sc in hard:
        r = runs[e].get(sc)
        if not r:
            continue
        print(f"    {sc:26} {r['crumple']:>3}/{r['nose']:>3}/{r['cabin']:>4}/{r['tail']:>3} | head -{r['head']} | door {r['door']} | {r['driver_g']:.0f} g"
              f"{' DIED' if r['died'] else ''}{' glass' if r['glass'] else ''} | tilt {r['tilt']:.0f}° | off {','.join(r['off'])}{' torn ' + str(r['torn']) if r['torn'] else ''}")
