#!/usr/bin/env python3
"""A checkpoint to resume training from a shipped snapshot (D-98).

A round's `checkpoint.pt` is its last iteration, but what ships is often a snapshot from
before it (`walk-104_02-r100-kerb` is snapshot 8,200 of a round that ran to 8,951). A GMPL
file holds only the actor, with the observation normalisation folded into its first layer
(`ppo.export_gmpl`). This unfolds that layer with the round's own normalisation and puts the
snapshot's actor into the round's checkpoint, keeping the checkpoint's critic, optimiser and
statistics, so `ppo.py --resume` continues from the policy that ships:

    train/.venv/bin/python train/unfold.py SNAPSHOT.gmpl ROUND/checkpoint.pt OUT.pt \
        [--iter N] [--samples N]

It checks itself: the unfolded actor, run with the checkpoint's normalisation, gives the
snapshot's outputs on random observations, and it prints the largest difference.
"""

import argparse
import struct
import sys

import numpy as np
import torch


def read_gmpl(path):
    """(header dict, [(weight (out × in), bias (out,)), ...]) of a GMPL file, version 4."""
    b = open(path, "rb").read()
    if b[:4] != b"GMPL":
        sys.exit(f"{path} is not a GMPL file")
    o = 4
    version, obs_len, act_len, repeat, mode, share, n = struct.unpack_from("<IIIIIfI", b, o)
    o += struct.calcsize("<IIIIIfI")
    if version != 4:
        sys.exit(f"{path}: GMPL version {version}, this reads 4")
    motion = b[o : o + n].decode()
    o += n
    (n,) = struct.unpack_from("<I", b, o)
    o += 4
    body = b[o : o + n].decode()
    o += n
    (layers,) = struct.unpack_from("<I", b, o)
    o += 4
    out = []
    for _ in range(layers):
        rows, cols = struct.unpack_from("<II", b, o)
        o += 8
        w = np.frombuffer(b, dtype="<f4", count=rows * cols, offset=o).reshape(rows, cols)
        o += rows * cols * 4
        bias = np.frombuffer(b, dtype="<f4", count=rows, offset=o)
        o += rows * 4
        out.append((w.astype(np.float64), bias.astype(np.float64)))
    head = dict(obs_len=obs_len, act_len=act_len, repeat=repeat, mode=mode, share=share,
                motion=motion, body=body)
    return head, out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("snapshot", help="the shipped GMPL file")
    ap.add_argument("checkpoint", help="the checkpoint.pt of the round it came from")
    ap.add_argument("out", help="where to write the checkpoint to resume from")
    ap.add_argument("--iter", type=int, default=None, help="the snapshot's iteration (default: the checkpoint's)")
    ap.add_argument("--samples", type=int, default=None, help="samples at that iteration (default: the checkpoint's)")
    args = ap.parse_args()

    head, layers = read_gmpl(args.snapshot)
    ck = torch.load(args.checkpoint, map_location="cpu", weights_only=False)
    sd = ck["agent"]
    keys = [("actor.0.weight", "actor.0.bias"), ("actor.2.weight", "actor.2.bias"),
            ("actor.4.weight", "actor.4.bias")]
    if len(layers) != len(keys):
        sys.exit(f"{args.snapshot}: {len(layers)} layers, the trainer's actor has {len(keys)}")
    for (wk, bk), (w, b) in zip(keys, layers):
        if tuple(sd[wk].shape) != w.shape or tuple(sd[bk].shape) != b.shape:
            sys.exit(f"{wk}: the checkpoint's {tuple(sd[wk].shape)}, the snapshot's {w.shape}")
    a = ck["args"]
    for k in ("motion", "share", "body"):
        if str(a.get(k)) != str(head[k]) and not (k == "share" and abs(float(a[k]) - head[k]) < 1e-6):
            sys.exit(f"the checkpoint's {k} is {a.get(k)!r}, the snapshot's {head[k]!r}")
    mean = np.asarray(ck["obs_mean"], dtype=np.float64)
    std = np.sqrt(np.asarray(ck["obs_var"], dtype=np.float64) + 1e-8)
    # export folded y = W (x - mean) / std + b as W' = W / std, b' = b - W' mean
    w0, b0 = layers[0]
    unfolded = [(w0 * std[None, :], b0 + w0 @ mean)] + layers[1:]
    for (wk, bk), (w, b) in zip(keys, unfolded):
        sd[wk] = torch.tensor(w, dtype=sd[wk].dtype)
        sd[bk] = torch.tensor(b, dtype=sd[bk].dtype)

    # the check: the snapshot's own loops against the unfolded actor on normalised input
    rng = np.random.default_rng(1)
    x = mean + std * rng.standard_normal((256, mean.shape[0])).clip(-3, 3)
    h = x
    for i, (w, b) in enumerate(layers):
        h = h @ w.T + b
        if i < len(layers) - 1:
            h = np.tanh(h)
    g = torch.tensor((x - mean) / std, dtype=torch.float32)
    with torch.no_grad():
        for i, (wk, bk) in enumerate(keys):
            g = g @ sd[wk].T + sd[bk]
            if i < len(keys) - 1:
                g = torch.tanh(g)
    diff = float(np.abs(g.double().numpy() - h).max())
    print(f"{args.snapshot} into {args.checkpoint} (iteration {ck['iter']}): largest difference "
          f"{diff:.2e} over 256 observations")
    if diff > 1e-3:
        sys.exit("the unfolded actor does not match the snapshot")
    if args.iter is not None:
        ck["iter"] = args.iter
    if args.samples is not None:
        ck["samples"] = args.samples
    ck["agent"] = sd
    torch.save(ck, args.out)
    print(f"wrote {args.out}: resumes at iteration {ck['iter']}, {ck['samples'] / 1e6:.2f}M samples")


if __name__ == "__main__":
    main()
