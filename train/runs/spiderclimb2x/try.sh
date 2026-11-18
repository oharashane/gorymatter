#!/bin/bash
# D-187's second addition: the quick lab try of each foot's own choice and the front pair's pay
# (four runs from the first night's climb-b, MIN minutes each on cores 4 to 7, the second night's
# sustain pay under all), then each run's end and last snapshots on the first night's 24 walls.
cd /home/shane/gorymatter-worktrees/climbship
O=train/runs/spiderclimb2x
PY=/home/shane/Desktop/gorymatter/train/.venv/bin/python
MIN=${MIN:-90}
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 CUDA_VISIBLE_DEVICES=
go() { # name cpu pay choose resume
  env LAB_CLIMB_PAY=$3 LAB_CLIMB_CHOOSE=$4 LAB_CLIMB_HEIGHTS=2,8 taskset -c $2 nice -n 19 $PY train/ppo.py \
    --task spiderclimb --mode track --share 0.5 --body spider-town --envs 16 --snapshot-every 50 \
    --minutes $MIN --eval-every 0 --log-std -0.7 --seed 3 --resume $O/$5 --run $O/$1 > $O/$1.log 2>&1
}
go x0-sustain 4 sustain 0 resume-climb-b.pt &
go x1-choose 5 sustain 1 resume-climb-b-wide.pt &
go x2-choose-front 6 front 1 resume-climb-b-wide.pt &
go x3-front 7 front 0 resume-climb-b.pt &
wait
for r in x0-sustain x1-choose x2-choose-front x3-front; do
  ( for f in $O/$r/latest.gmpl $(ls $O/$r/it*.gmpl | sort | tail -4); do
      echo "$r $(basename $f) $(env -u LAB_CLIMB_PAY -u LAB_CLIMB_CHOOSE -u LAB_CLIMB_HEIGHTS taskset -c ${CPU:-4-7} nice -n 19 target/release/lab spider-climb $f 24 9000 2>&1 | grep '^spider-climb, ' | sed 's/.*mean return/return/')"
    done > $O/$r.checks ) &
done
wait
cat $O/*.checks
