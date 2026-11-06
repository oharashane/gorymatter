"""Each trial: the floor under the lower foot over time (its lowest point, the feet's bones'
ends), the pelvis's height and its travel, to find the ones that step up 0.4 to 0.6 m."""
import sys
sys.path.insert(0, "/home/shane/Desktop/gorymatter-climb2/train")
import numpy as np
import retarget as rt

d = sys.argv[1]
for t in sys.argv[2:]:
    s = str(int(t.split("_")[0]))
    rate = 60.0 if 77 <= int(s) <= 86 else 120.0
    bones = rt.read_asf(f"{d}/{s}.asf")
    frames = rt.read_amc(f"{d}/{t}.amc")
    low, root, xz = [], [], []
    for f in frames:
        rot, pos = rt.forward(bones, f)
        feet = [pos[b][1] for b in ("lfoot", "rfoot", "ltoes", "rtoes") if b in pos]
        low.append(min(feet))
        root.append(pos["root"][1])
        xz.append((pos["root"][0], pos["root"][2]))
    low, root, xz = np.array(low), np.array(root), np.array(xz)
    n = len(frames)
    step = max(1, int(rate * 0.5))
    f0 = np.median(low[: max(1, int(rate * 0.5))])
    travel = np.linalg.norm(xz[-1] - xz[0])
    print(f"{t}: {n} frames, {n / rate:.1f} s, pelvis travels {travel:.2f} m; "
          f"lower foot from {low.min() - f0:+.2f} to {low.max() - f0:+.2f} m of its start; "
          f"pelvis {root.min():.2f} to {root.max():.2f} m")
    print("   lower foot every 0.5 s:", " ".join(f"{v - f0:+.2f}" for v in low[::step]))
