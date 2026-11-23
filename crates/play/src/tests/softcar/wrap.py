"""D-202's addition, the owner's: "i would imagine the front becoming concave, wrapping around the
post". Variants of a car's file whose front bumper and grille are cut across into pieces, each on
its own mount with the whole one's spring and crush (a post meeting one piece meets what the whole
bumper had), so the piece the post meets goes in and the ones beside it stay.

  python3 crates/play/src/tests/softcar/wrap.py CAR N OUT_DIR [GRILLE_N] [heavy]

writes OUT_DIR/CAR.toml from vehicles/CAR.toml: the bumper in N pieces (odd: the middle one keeps
its id, `front_bumper`), the grille in GRILLE_N (3 if not given; 1 leaves it whole). `heavy`: each
bumper piece the whole bumper's mass, what they gain taken from the chassis, its centre of mass
moved back so the car's stays (a light piece between the post and the car came back off faster).
"""
import pathlib, re, sys, tomllib

ROOT = pathlib.Path(__file__).resolve().parents[5]


def split(text, pid, n, gap=0.01, heavy=False):
    """The `[[panel]]` block with id `pid` cut across into `n` pieces."""
    blocks = re.split(r"(?m)^(?=\[\[panel\]\])", text)
    for i, b in enumerate(blocks):
        if not re.search(rf'(?m)^id = "{pid}"\s*$', b):
            continue
        p = tomllib.loads(b)["panel"][0]
        w = p["size"][0]
        piece = w / n
        out = []
        for k in range(n):
            x = p["at"][0] - w / 2 + piece * (k + 0.5)
            mid = n // 2
            name = pid if k == mid else f"{pid}_{'l' if k > mid else 'r'}{abs(k - mid)}"
            # (left is +x in the car's frame)
            nb = re.sub(rf'(?m)^id = "{pid}"', f'id = "{name}"', b, count=1)
            nb = re.sub(r"(?m)^at = \[[^\]]*\]",
                        f"at = [{x:.4f}, {p['at'][1]}, {p['at'][2]}]", nb, count=1)
            nb = re.sub(r"(?m)^size = \[[^\]]*\]",
                        f"size = [{piece - gap:.4f}, {p['size'][1]}, {p['size'][2]}]", nb, count=1)
            m = p["mass"] if heavy else p["mass"] / n
            nb = re.sub(r"(?m)^mass = [\d.]+", f"mass = {m:.3f}", nb, count=1)
            if k != mid:
                nb = re.sub(r"(?m)^# \(a sprung bumper.*\n", "", nb)
            out.append(nb if nb.endswith("\n\n") or k == n - 1 else nb.rstrip("\n") + "\n\n")
        blocks[i] = "".join(out)
        if not blocks[i].endswith("\n\n"):
            blocks[i] = blocks[i].rstrip("\n") + "\n\n"
        return "".join(blocks)
    raise SystemExit(f"no panel {pid}")


if __name__ == "__main__":
    car, n, out = sys.argv[1], int(sys.argv[2]), pathlib.Path(sys.argv[3])
    gn = int(sys.argv[4]) if len(sys.argv) > 4 else 3
    text = (ROOT / "vehicles" / f"{car}.toml").read_text()
    heavy = "heavy" in sys.argv[5:]
    if heavy:
        f = tomllib.loads(text)
        p = next(q for q in f["panel"] if q["id"] == "front_bumper")
        gain = p["mass"] * (n - 1)
        ch = f["chassis"]
        m0 = ch["mass"]
        com = list(ch.get("centre_of_mass", [0.0, 0.0, 0.0]))
        com[2] = (m0 * com[2] - gain * p["at"][2]) / (m0 - gain)
        text = re.sub(r"(?m)^mass = [\d.]+(?=\s*(#.*)?$)", f"mass = {m0 - gain:g}", text, count=1)
        text = re.sub(r"(?m)^centre_of_mass = \[[^\]]*\]",
                      f"centre_of_mass = [{com[0]}, {com[1]}, {com[2]:.6f}]", text, count=1)
    text = split(text, "front_bumper", n, heavy=heavy)
    if gn > 1:
        text = split(text, "grille", gn)
    out.mkdir(parents=True, exist_ok=True)
    (out / f"{car}.toml").write_text(text)
    tomllib.loads(text)
    print(out / f"{car}.toml")
