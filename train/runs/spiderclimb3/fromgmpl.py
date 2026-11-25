"""D-187's second addition, the third night: a checkpoint to resume from, rebuilt from a snapshot.

The second night's pick is a snapshot (`it016000.gmpl`: the actor alone, its observation
normalisation folded into the first layer), not a checkpoint; the run's checkpoint is its end
(it016281). This takes everything but the actor from that checkpoint (the critic, the running
normalisations, the optimiser, the exploration) and puts the snapshot's actor in, its first layer
unfolded through the checkpoint's normalisation (W = W' sigma, b = b' + W' mu), so the actor acts
exactly as the snapshot does. The iteration count is the snapshot's; the samples scaled to match.

    python train/runs/spiderclimb3/fromgmpl.py SNAPSHOT.gmpl CHECKPOINT.pt OUT.pt ITER
"""
import struct
import sys

import numpy as np
import torch

snap, ckpt, dst, it = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
raw = open(snap, "rb").read()
assert raw[:4] == b"GMPL", f"{snap}: not a policy file"
o = 4
ver, obs_len, act_len, _repeat, _mode, _share, nlen = struct.unpack_from("<IIIIIfI", raw, o)
assert ver == 4, f"{snap}: version {ver}"
o += 28 + nlen
(blen,) = struct.unpack_from("<I", raw, o)
o += 4 + blen
(nl,) = struct.unpack_from("<I", raw, o)
o += 4
ws, bs = [], []
for _ in range(nl):
    r, c = struct.unpack_from("<II", raw, o)
    o += 8
    ws.append(np.frombuffer(raw, "<f4", r * c, o).reshape(r, c).astype(np.float64))
    o += 4 * r * c
    bs.append(np.frombuffer(raw, "<f4", r, o).astype(np.float64))
    o += 4 * r
assert o == len(raw), f"{snap}: {len(raw) - o} bytes left over"

ck = torch.load(ckpt, map_location="cpu", weights_only=False)
mean = np.asarray(ck["obs_mean"], dtype=np.float64)
std = np.sqrt(np.asarray(ck["obs_var"], dtype=np.float64) + 1e-8)
w0 = ws[0] * std[None, :]
b0 = bs[0] + ws[0] @ mean
ws[0], bs[0] = w0, b0
sd = ck["agent"]
for k, (w, b) in zip((0, 2, 4), zip(ws, bs)):
    old = sd[f"actor.{k}.weight"]
    assert tuple(old.shape) == w.shape, f"actor.{k}: {tuple(old.shape)} against {w.shape}"
    sd[f"actor.{k}.weight"] = torch.tensor(w, dtype=old.dtype)
    sd[f"actor.{k}.bias"] = torch.tensor(b, dtype=old.dtype)
ck["agent"] = sd
ck["samples"] = int(ck["samples"] * it / ck["iter"])
was = ck["iter"]
ck["iter"] = it
torch.save(ck, dst)
print(f"{snap} + {ckpt} (it{was:06d}) -> {dst}: {obs_len} in, {act_len} out, iteration {it}")
