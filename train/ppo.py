#!/usr/bin/env python3
"""PPO for gorymatter's learned body.

Runs the lab's environment server (build it first: `cargo build --release -p lab --bin env`)
and trains a policy on the GPU: observations in, joint targets out, as `crates/lab/src/learn.rs`
defines them. The environment is the physics; this file is only the optimiser. It writes
`latest.gmpl` (the file the lab reads with `lab policy`) and a CSV log under
`train/runs/<task>-<stamp>/`, and every so often asks the lab to put the latest policy
through the shove ladder, the same test the hand-written controller takes.

    train/.venv/bin/python train/ppo.py --task stand --minutes 60

PPO as in Schulman et al. 2017 with the usual furniture: GAE, clipped objective, a running
observation normalisation (folded into the first layer on export, so the runtime stays plain
loops), returns-scaled rewards, advantage normalisation, orthogonal init. Nothing exotic;
this problem does not need it.
"""

import argparse
import csv
import os
import struct
import subprocess
import sys
import time

import numpy as np
import torch
import torch.nn as nn

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ENV_BIN = os.path.join(ROOT, "target", "release", "env")
LAB_BIN = os.path.join(ROOT, "target", "release", "lab")
TASKS = {"stand": 0, "climb": 1, "walk": 2, "steer": 3, "getup": 4, "crawl": 5, "spider": 6, "trooper": 7,
         "spiderclimb": 9, "drive": 10, "bite": 11}
PLAY_BIN = os.path.join(ROOT, "target", "release", "play")
# Tasks of bodies other than the humanoid: no shove ladder for them (`lab policy` tests the
# humanoid), and the policy names its body (D-29: the spider, `lab::spider`; D-187's addition: its
# climb onto a wall, `lab::spider_wall`, on the town's build `spider-town`).
NOT_HUMAN = {"spider", "trooper", "spiderclimb", "drive"}
MODES = {"targets": 0, "residual": 1, "track": 2}


class EnvServer:
    """N environments behind the lab's `env` binary, over a pipe (see its header comment)."""

    def __init__(self, envs, task, repeat, mode, seed, cmd=None):
        self.n = envs
        # (a command of its own: the driving gym, D-201, is play's `--drive-env`, its replies on
        # fd 3 and the game's own printing kept out of the pipe)
        self.p = subprocess.Popen(
            cmd if cmd else [ENV_BIN], shell=bool(cmd), stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0
        )
        self._write(struct.pack("<IIIIQ", envs, TASKS[task], repeat, MODES[mode], seed))
        self.obs_len, self.act_len = struct.unpack("<II", self._read(8))
        self.obs = self._rows(self.obs_len)

    def _write(self, b):
        self.p.stdin.write(b)
        self.p.stdin.flush()

    def _read(self, n):
        buf = bytearray()
        while len(buf) < n:
            chunk = self.p.stdout.read(n - len(buf))
            if not chunk:
                raise RuntimeError("the env server closed")
            buf += chunk
        return bytes(buf)

    def _rows(self, width):
        raw = self._read(self.n * width * 4)
        return np.frombuffer(raw, dtype=np.float32).reshape(self.n, width).copy()

    def step(self, actions):
        """Targets in [-1, 1] (n × act_len) → next observations, rewards, dones. A done env's
        observation is already its next episode's first."""
        self._write(b"\x01" + np.ascontiguousarray(actions, dtype=np.float32).tobytes())
        rows = self._rows(self.obs_len + 2)
        return rows[:, : self.obs_len], rows[:, self.obs_len], rows[:, self.obs_len + 1] > 0.5

    def reset(self):
        self._write(b"\x02")
        return self._rows(self.obs_len)

    def close(self):
        try:
            self._write(b"\x00")
        except Exception:
            pass
        try:
            self.p.wait(timeout=5)
        except Exception:
            self.p.kill()


class RunningMeanStd:
    def __init__(self, shape, eps=1e-4):
        self.mean = np.zeros(shape, dtype=np.float64)
        self.var = np.ones(shape, dtype=np.float64)
        self.count = eps

    def update(self, x):
        x = np.asarray(x, dtype=np.float64).reshape(-1, *self.mean.shape)
        b_mean, b_var, b_count = x.mean(0), x.var(0), x.shape[0]
        delta = b_mean - self.mean
        tot = self.count + b_count
        self.mean = self.mean + delta * b_count / tot
        m_a = self.var * self.count
        m_b = b_var * b_count
        self.var = (m_a + m_b + delta**2 * self.count * b_count / tot) / tot
        self.count = tot

    @property
    def std(self):
        return np.sqrt(self.var + 1e-8)


def layer(inp, out, gain):
    l = nn.Linear(inp, out)
    nn.init.orthogonal_(l.weight, gain)
    nn.init.zeros_(l.bias)
    return l


class Agent(nn.Module):
    def __init__(self, obs_len, act_len, hidden, log_std=-0.5):
        super().__init__()
        self.actor = nn.Sequential(
            layer(obs_len, hidden, np.sqrt(2)),
            nn.Tanh(),
            layer(hidden, hidden, np.sqrt(2)),
            nn.Tanh(),
            layer(hidden, act_len, 0.01),
        )
        self.critic = nn.Sequential(
            layer(obs_len, hidden, np.sqrt(2)),
            nn.Tanh(),
            layer(hidden, hidden, np.sqrt(2)),
            nn.Tanh(),
            layer(hidden, 1, 1.0),
        )
        self.log_std = nn.Parameter(torch.full((act_len,), float(log_std)))

    def dist(self, obs):
        mean = torch.tanh(self.actor(obs))
        return torch.distributions.Normal(mean, self.log_std.exp())

    def value(self, obs):
        return self.critic(obs).squeeze(-1)


def export_gmpl(agent, obs_rms, repeat, mode, path, share=0.5, motion="", body=""):
    """The actor as the lab reads it: `GMPL`, version 4, widths, repeat, mode, the correction
    share, the clip's name and the body's name, three layers with the observation
    normalisation folded into the first (y = W (x - μ)/σ + b)."""
    linears = [m for m in agent.actor if isinstance(m, nn.Linear)]
    ws = [m.weight.detach().cpu().double().numpy() for m in linears]
    bs = [m.bias.detach().cpu().double().numpy() for m in linears]
    mean, std = obs_rms.mean, obs_rms.std
    ws[0] = ws[0] / std[None, :]
    bs[0] = bs[0] - ws[0] @ mean
    obs_len, act_len = ws[0].shape[1], ws[-1].shape[0]
    out = bytearray(b"GMPL")
    name = motion.encode()
    out += struct.pack("<IIIIIfI", 4, obs_len, act_len, repeat, MODES[mode], float(share), len(name))
    out += name
    body = body.encode()
    out += struct.pack("<I", len(body)) + body
    out += struct.pack("<I", len(ws))
    for w, b in zip(ws, bs):
        out += struct.pack("<II", w.shape[0], w.shape[1])
        out += w.astype("<f4").tobytes()
        out += b.astype("<f4").tobytes()
    tmp = path + ".tmp"
    with open(tmp, "wb") as f:
        f.write(out)
    os.replace(tmp, path)


def ladder(path, task="stand"):
    """The lab's tests on a policy file (`lab policy FILE TASK`): the largest shove survived,
    N·s, when standing; nan otherwise, with the lab's output."""
    try:
        out = subprocess.run(
            [LAB_BIN, "policy", path, task], capture_output=True, text=True, timeout=900
        ).stdout
    except Exception as e:
        return float("nan"), str(e)
    for line in out.splitlines():
        if line.startswith("largest shove survived:"):
            return float(line.split(":")[1].split()[0]), out
    return float("nan"), out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--task", choices=TASKS, default="stand")
    ap.add_argument("--envs", type=int, default=2 * (os.cpu_count() or 4))
    ap.add_argument("--repeat", type=int, default=2, help="physics ticks per decision")
    ap.add_argument("--mode", choices=MODES, default="targets", help="targets outright, residual corrections on the hand-written balancer, or track: corrections on the task's reference clip")
    ap.add_argument("--log-std", type=float, default=None, help="initial exploration, log of the std in action units (default -0.5); with --resume, resets the checkpoint's")
    ap.add_argument("--steps", type=int, default=256, help="decisions per env per iteration")
    ap.add_argument("--minibatch", type=int, default=1024)
    ap.add_argument("--epochs", type=int, default=5)
    ap.add_argument("--lr", type=float, default=3e-4)
    ap.add_argument("--gamma", type=float, default=0.99)
    ap.add_argument("--lam", type=float, default=0.95)
    ap.add_argument("--clip", type=float, default=0.2)
    ap.add_argument("--entropy", type=float, default=0.0)
    ap.add_argument("--vf", type=float, default=0.5)
    ap.add_argument("--max-grad", type=float, default=0.5)
    ap.add_argument("--target-kl", type=float, default=0.03)
    ap.add_argument("--hidden", type=int, default=128)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--minutes", type=float, default=60.0, help="wall-clock budget")
    ap.add_argument("--eval-every", type=int, default=20, help="iterations between ladders")
    ap.add_argument("--snapshot-every", type=int, default=0, help="keep it<N>.gmpl every N iterations, for selection afterwards")
    ap.add_argument("--motion", default="", help="track mode: the clip to track, a GMCL path under the repo (default: the task's own, the procedural walk); written into the policy")
    ap.add_argument("--share", type=float, default=0.5, help="track mode: how far a correction may reach, as a share of each joint's range; written into the policy")
    ap.add_argument("--body", default="", help="the body to train, a GMBD path under the repo (default: the capsule man), or for the spider its build's name (default `spider`, spider3's); written into the policy")
    ap.add_argument("--resume", default=None, help="a checkpoint .pt to continue from")
    ap.add_argument("--run", default=None, help="run directory (default: a new one)")
    args = ap.parse_args()

    if args.task == "drive":
        if not os.path.exists(PLAY_BIN):
            sys.exit(f"{PLAY_BIN} is missing: cargo build --release -p play")
    elif not os.path.exists(ENV_BIN):
        sys.exit(f"{ENV_BIN} is missing: cargo build --release -p lab --bins")
    if args.motion:
        if not os.path.exists(os.path.join(ROOT, args.motion)):
            sys.exit(f"{args.motion} is not under the repo")
        os.environ["LAB_CLIP"] = os.path.join(ROOT, args.motion)
    os.environ["LAB_SHARE"] = str(args.share)
    if args.body and args.task not in NOT_HUMAN:
        if not os.path.exists(os.path.join(ROOT, args.body)):
            sys.exit(f"{args.body} is not under the repo")
        os.environ["LAB_BODY"] = os.path.join(ROOT, args.body)
    if args.task in NOT_HUMAN:
        args.eval_every = 0
        if not args.body:
            args.body = "spider-town" if args.task == "spiderclimb" else args.task
        # (the driving gym's policy names no body: "drive", its vehicles the gym's own, D-201)
        # (the spider's build by name, `lab::spider::Build::from_name`: `spider` is spider3's,
        # `spider-gait` the one gmgof's walk runs on, D-48; in track mode the policy corrects
        # that walk by --share of each joint's travel. The black robots, D-183: --body is the
        # walk's style, `lab::march::Style`, the body every look shares, `bodies/trooper.gmbd`;
        # the policy corrects `march::Walker` by --share)
        if args.task == "drive":
            pass
        elif args.task == "trooper":
            if args.body == "trooper":
                args.body = "march"
            os.environ["LAB_ROBOT_STYLE"] = args.body
            os.environ["LAB_BODY"] = os.path.join(ROOT, "bodies", "trooper.gmbd")
        else:
            os.environ["LAB_SPIDER_BODY"] = args.body
    torch.manual_seed(args.seed)
    np.random.seed(args.seed)
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    stamp = time.strftime("%Y%m%d-%H%M")
    run_dir = args.run or os.path.join(ROOT, "train", "runs", f"{args.task}-{stamp}")
    os.makedirs(run_dir, exist_ok=True)
    latest = os.path.join(run_dir, "latest.gmpl")
    best_path = os.path.join(run_dir, "best.gmpl")

    env_cmd = None
    if args.task == "drive":
        env_cmd = f"exec '{PLAY_BIN}' --drive-env 3>&1 1>>'{os.path.join(run_dir, 'env.log')}' 2>&1"
    env = EnvServer(args.envs, args.task, args.repeat, args.mode, args.seed * 1000, env_cmd)
    obs_len, act_len = env.obs_len, env.act_len
    agent = Agent(obs_len, act_len, args.hidden, -0.5 if args.log_std is None else args.log_std).to(device)
    opt = torch.optim.Adam(agent.parameters(), lr=args.lr, eps=1e-5)
    obs_rms = RunningMeanStd((obs_len,))
    ret_rms = RunningMeanStd(())
    start_iter, samples = 0, 0
    if args.resume:
        ck = torch.load(args.resume, map_location=device, weights_only=False)
        agent.load_state_dict(ck["agent"])
        opt.load_state_dict(ck["opt"])
        obs_rms.mean, obs_rms.var, obs_rms.count = ck["obs_mean"], ck["obs_var"], ck["obs_count"]
        ret_rms.mean, ret_rms.var, ret_rms.count = ck["ret_mean"], ck["ret_var"], ck["ret_count"]
        start_iter, samples = ck["iter"], ck["samples"]
        if args.log_std is not None:
            with torch.no_grad():
                agent.log_std.fill_(float(args.log_std))
    print(
        f"{args.task} ({args.mode}): {args.envs} envs, repeat {args.repeat}, obs {obs_len}, act {act_len}, "
        f"{device}, run {run_dir}",
        flush=True,
    )

    n, T = args.envs, args.steps
    obs_buf = torch.zeros((T, n, obs_len), device=device)
    act_buf = torch.zeros((T, n, act_len), device=device)
    logp_buf = torch.zeros((T, n), device=device)
    rew_buf = torch.zeros((T, n), device=device)
    done_buf = torch.zeros((T, n), device=device)
    val_buf = torch.zeros((T, n), device=device)
    raw_buf = np.zeros((T, n, obs_len), dtype=np.float32)

    obs = env.obs
    ep_ret = np.zeros(n)
    ep_len = np.zeros(n, dtype=np.int64)
    disc_ret = np.zeros(n)
    finished_ret, finished_len = [], []
    best_ladder = -1.0
    # (a body without the ladder keeps its best by its episodes' return, averaged over the
    # last 10 iterations)
    recent_ret, best_ret = [], -float("inf")
    log_path = os.path.join(run_dir, "log.csv")
    new_log = not os.path.exists(log_path)
    log = open(log_path, "a", newline="")
    writer = csv.writer(log)
    if new_log:
        writer.writerow(
            ["iter", "samples", "minutes", "sps", "ep_return", "ep_len", "ep_max_len",
             "episodes", "policy_loss", "value_loss", "entropy", "kl", "std", "ladder"]
        )
    t0 = time.time()
    it = start_iter
    while (time.time() - t0) / 60 < args.minutes:
        it += 1
        finished_ret.clear()
        finished_len.clear()
        t_roll = time.time()
        with torch.no_grad():
            for t in range(T):
                raw_buf[t] = obs
                o = torch.as_tensor(
                    np.clip((obs - obs_rms.mean) / obs_rms.std, -10, 10), dtype=torch.float32, device=device
                )
                dist = agent.dist(o)
                a = dist.sample()
                logp = dist.log_prob(a).sum(-1)
                v = agent.value(o)
                next_obs, r, done = env.step(a.clamp(-1, 1).cpu().numpy())
                ep_ret += r
                ep_len += 1
                disc_ret = disc_ret * args.gamma + r
                ret_rms.update(disc_ret)
                obs_buf[t], act_buf[t], logp_buf[t], val_buf[t] = o, a, logp, v
                rew_buf[t] = torch.as_tensor(r / ret_rms.std, dtype=torch.float32, device=device)
                done_buf[t] = torch.as_tensor(done, dtype=torch.float32, device=device)
                for i in np.flatnonzero(done):
                    finished_ret.append(ep_ret[i])
                    finished_len.append(ep_len[i])
                    ep_ret[i] = ep_len[i] = disc_ret[i] = 0
                obs = next_obs
            obs_rms.update(raw_buf.reshape(-1, obs_len))
            o = torch.as_tensor(
                np.clip((obs - obs_rms.mean) / obs_rms.std, -10, 10), dtype=torch.float32, device=device
            )
            last_v = agent.value(o)
            adv = torch.zeros_like(rew_buf)
            gae = torch.zeros(n, device=device)
            for t in reversed(range(T)):
                nv = last_v if t == T - 1 else val_buf[t + 1]
                nonterm = 1.0 - done_buf[t]
                delta = rew_buf[t] + args.gamma * nv * nonterm - val_buf[t]
                gae = delta + args.gamma * args.lam * nonterm * gae
                adv[t] = gae
            ret = adv + val_buf
        roll_s = time.time() - t_roll
        samples += T * n

        b_obs = obs_buf.reshape(-1, obs_len)
        b_act = act_buf.reshape(-1, act_len)
        b_logp = logp_buf.reshape(-1)
        b_adv = adv.reshape(-1)
        b_ret = ret.reshape(-1)
        b_val = val_buf.reshape(-1)
        total = T * n
        pl = vl = ent = kl = 0.0
        updates = 0
        stop = False
        for _ in range(args.epochs):
            perm = torch.randperm(total, device=device)
            for s in range(0, total, args.minibatch):
                idx = perm[s : s + args.minibatch]
                dist = agent.dist(b_obs[idx])
                logp = dist.log_prob(b_act[idx]).sum(-1)
                ratio = (logp - b_logp[idx]).exp()
                madv = b_adv[idx]
                madv = (madv - madv.mean()) / (madv.std() + 1e-8)
                p1 = -madv * ratio
                p2 = -madv * ratio.clamp(1 - args.clip, 1 + args.clip)
                policy_loss = torch.max(p1, p2).mean()
                v = agent.value(b_obs[idx])
                v_clip = b_val[idx] + (v - b_val[idx]).clamp(-args.clip, args.clip)
                value_loss = 0.5 * torch.max((v - b_ret[idx]) ** 2, (v_clip - b_ret[idx]) ** 2).mean()
                entropy = dist.entropy().sum(-1).mean()
                loss = policy_loss + args.vf * value_loss - args.entropy * entropy
                opt.zero_grad()
                loss.backward()
                nn.utils.clip_grad_norm_(agent.parameters(), args.max_grad)
                opt.step()
                with torch.no_grad():
                    approx_kl = ((ratio - 1) - (logp - b_logp[idx])).mean().item()
                pl += policy_loss.item()
                vl += value_loss.item()
                ent += entropy.item()
                kl += approx_kl
                updates += 1
                if args.target_kl and approx_kl > 1.5 * args.target_kl:
                    stop = True
                    break
            if stop:
                break

        export_gmpl(agent, obs_rms, args.repeat, args.mode, latest, args.share, args.motion, args.body)
        if args.snapshot_every and it % args.snapshot_every == 0:
            export_gmpl(agent, obs_rms, args.repeat, args.mode, os.path.join(run_dir, f"it{it:06d}.gmpl"), args.share, args.motion, args.body)
        # (written aside and moved into place: a run stopped mid-write by a deadline, D-98,
        # leaves the last whole checkpoint for the next round to resume from)
        ck_path = os.path.join(run_dir, "checkpoint.pt")
        torch.save(
            {
                "agent": agent.state_dict(), "opt": opt.state_dict(),
                "obs_mean": obs_rms.mean, "obs_var": obs_rms.var, "obs_count": obs_rms.count,
                "ret_mean": ret_rms.mean, "ret_var": ret_rms.var, "ret_count": ret_rms.count,
                "iter": it, "samples": samples, "args": vars(args),
            },
            ck_path + ".tmp",
        )
        os.replace(ck_path + ".tmp", ck_path)
        survived = ""
        if args.task in NOT_HUMAN and finished_ret:
            recent_ret.append(float(np.mean(finished_ret)))
            recent_ret[:] = recent_ret[-10:]
            if len(recent_ret) == 10 and np.mean(recent_ret) > best_ret:
                best_ret = float(np.mean(recent_ret))
                export_gmpl(agent, obs_rms, args.repeat, args.mode, best_path, args.share, args.motion, args.body)
        if args.eval_every and it % args.eval_every == 0:
            got, _ = ladder(latest)
            survived = got
            if got > best_ladder:
                best_ladder = got
                export_gmpl(agent, obs_rms, args.repeat, args.mode, best_path, args.share, args.motion, args.body)
        minutes = (time.time() - t0) / 60
        row = [
            it, samples, round(minutes, 2), int(T * n / roll_s),
            round(float(np.mean(finished_ret)), 3) if finished_ret else "",
            round(float(np.mean(finished_len)), 1) if finished_len else "",
            int(np.max(finished_len)) if finished_len else "",
            len(finished_ret),
            round(pl / max(updates, 1), 4), round(vl / max(updates, 1), 4),
            round(ent / max(updates, 1), 3), round(kl / max(updates, 1), 4),
            round(agent.log_std.exp().mean().item(), 3), survived,
        ]
        writer.writerow(row)
        log.flush()
        print(
            f"it {it:4d}  {samples/1e6:6.2f}M  {minutes:5.1f} min  {row[3]:6d} sps  "
            f"return {row[4]!s:>8}  len {row[5]!s:>6} (max {row[6]!s:>4}, n {row[7]:3d})  "
            f"kl {row[11]:.4f}  std {row[12]:.3f}" + (f"  ladder {survived:.0f} N·s" if survived != "" else ""),
            flush=True,
        )
    env.close()
    if args.task in NOT_HUMAN:
        print(f"done: {it} iterations, {samples/1e6:.2f}M samples, latest {latest}")
        return
    got, out = ladder(latest, args.task)
    print(out)
    print(f"done: {it} iterations, {samples/1e6:.2f}M samples, latest {latest}; ladder {got:.0f} N·s, best seen {best_ladder:.0f} N·s")


if __name__ == "__main__":
    main()
