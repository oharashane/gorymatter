#!/bin/bash
# D-22: the city zombie's walk and run, two hours each more, with a sidewalk across the way in
# 60% of episodes (LAB_KERBS), keeping the -fl rounds' hand-overs (40% raised from the floor
# by the get-ups, half the rest from another gait's stride).
cd "$(dirname "$0")/../.."
P=policies/city-zombie
export LAB_KERBS=0.6
export LAB_FROM_FLOOR=$P/getup-140_08.gmpl,$P/getup-140_02.gmpl LAB_FROM_FLOOR_SHARE=0.4
export LAB_FROM_SHARE=0.5
LAB_FROM=$P/idle-city-zombie-fl.gmpl,$P/run-city-zombie-fl.gmpl \
  train/.venv/bin/python train/ppo.py --task walk --mode track --envs 24 --log-std -1.2 \
  --motion clips/walk-16_15.gmcl --body bodies/city-zombie.gmbd --minutes 120 --snapshot-every 40 \
  --resume train/runs/walk-city-zombie-16_15-fl/checkpoint.pt --run train/runs/walk-city-zombie-16_15-kerb \
  > train/runs/walk-city-zombie-16_15-kerb.log 2>&1
LAB_FROM=$P/idle-city-zombie-fl.gmpl,$P/walk-16_15-fl.gmpl \
  train/.venv/bin/python train/ppo.py --task walk --mode track --envs 24 --log-std -1.2 \
  --motion clips/run-city-zombie.gmcl --body bodies/city-zombie.gmbd --minutes 120 --snapshot-every 40 \
  --resume train/runs/walk-city-zombie-run-fl/checkpoint.pt --run train/runs/walk-city-zombie-run-kerb \
  > train/runs/walk-city-zombie-run-kerb.log 2>&1
echo done > train/runs/kerbs.done
