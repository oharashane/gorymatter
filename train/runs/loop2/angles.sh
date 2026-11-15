#!/bin/bash
# D-145's addition: the roadster coming in off line from the painted right-hand line at the foot, before (10.5) and after (15).
cd ~/gorymatter-worktrees/loop2
for sh in $1; do for a in 5 8 10 12 15 20; do
  LOOP_SHIFT=$sh LOOP_KMH=70,130 LOOP_FANS=1 LOOP_AIM=-3.3 LOOP_CROSS=0 LOOP_ANGLE=$a nice -n 19 taskset -c 0-7 cargo test -p play --release loop_window -- --ignored --nocapture --test-threads=1 2>&1 | grep -E "^LOOP|panicked" | sed "s/^/ANGLE $a SHIFT $sh /"
done; done
