"""D-187's second addition: a climbing policy's checkpoint widened to choose its feet too.

The first night's climb-b (24 outputs: every hinge's correction) given 8 more outputs, one a foot
(`LAB_CLIMB_CHOOSE=1`): their weights and biases zero, so it starts out choosing nothing (each foot
as the hand-written climb says) and doing what climb-b did; their exploration the others'; a fresh
optimiser. Everything else (its normalisation, its iteration count) as it was.

    python train/runs/spiderclimb2/widen.py IN.pt OUT.pt [EXTRA=8]
"""
import sys

import torch

src, dst = sys.argv[1], sys.argv[2]
extra = int(sys.argv[3]) if len(sys.argv) > 3 else 8
ck = torch.load(src, map_location="cpu", weights_only=False)
sd = ck["agent"]
w, b = sd["actor.4.weight"], sd["actor.4.bias"]
sd["actor.4.weight"] = torch.cat([w, torch.zeros(extra, w.shape[1])], 0)
sd["actor.4.bias"] = torch.cat([b, torch.zeros(extra)], 0)
ls = sd["log_std"]
sd["log_std"] = torch.cat([ls, torch.full((extra,), float(ls.mean()))], 0)
ck["agent"] = sd
# (a fresh optimiser for the wider net, its state laid out as torch.optim.Adam keeps it)
params = [sd[k].clone().requires_grad_(True) for k in sd]
ck["opt"] = torch.optim.Adam(params, lr=3e-4, eps=1e-5).state_dict()
torch.save(ck, dst)
print(f"{src} -> {dst}: {w.shape[0]} -> {w.shape[0] + extra} outputs")
