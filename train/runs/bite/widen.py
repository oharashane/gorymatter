#!/usr/bin/env python3
"""D-185's learned bite starts from the steerable walk: the steer policy's checkpoint
(train/runs/steer-city-zombie-16_15/checkpoint.pt: track mode on walk-16_15 at a share of 0.5 on
the city zombie) widened for the bite task's observation, which is the steer task's and then
`lab::bite::TARGET_OBS` numbers more. The actor's and the critic's first layers get that many
columns of zero weight, so the widened policy walks exactly as the steer policy does until
training finds a use for them; the observation's normalisation gets as many entries (mean 0,
variance 1); the optimiser's moments, the returns' normalisation and the iteration count start
again (the returns are the bite's now).

    train/.venv/bin/python train/runs/bite/widen.py SRC.pt OUT.pt EXTRA
"""
import sys

import numpy as np
import torch

src, out, extra = sys.argv[1], sys.argv[2], int(sys.argv[3])
ck = torch.load(src, map_location="cpu", weights_only=False)
sd = ck["agent"]
width = sd["actor.0.weight"].shape[1]
for net in ("actor", "critic"):
    w = sd[f"{net}.0.weight"]
    sd[f"{net}.0.weight"] = torch.cat([w, torch.zeros(w.shape[0], extra, dtype=w.dtype)], dim=1)
ck["obs_mean"] = np.concatenate([ck["obs_mean"], np.zeros(extra)])
ck["obs_var"] = np.concatenate([ck["obs_var"], np.ones(extra)])
ck["opt"]["state"] = {}
ck["ret_mean"], ck["ret_var"], ck["ret_count"] = np.zeros(()), np.ones(()), 1e-4
ck["iter"], ck["samples"] = 0, 0
torch.save(ck, out)
print(f"{src}: observation {width} wide, now {width + extra}; log std {sd['log_std'].mean().item():.2f}; written {out}")
