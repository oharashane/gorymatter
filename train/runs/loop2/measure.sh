#!/bin/bash
# D-145's addition: the cars on the loop, the final table (train/runs/loop2/final-*.txt).
cd ~/gorymatter-worktrees/loop2
t() { nice -n 19 taskset -c 0-7 cargo test -p play --release "$@" -- --ignored --nocapture --test-threads=1 2>&1 | grep -E "^(CARS|REACH|LOOP|GAP)|panicked"; }
K=50,60,70,80,90,100,110,120,130,140,150,160
( LOOP_CARS=cyber,sedan,muscle,hatch LOOP_KMH=$K t loop_cars
  LOOP_CARS=roadster LOOP_AIM=0,2,-2 LOOP_KMH=50,55,60,65,70,75,80,85,90 t loop_cars ) > train/runs/loop2/final-a.txt &
( LOOP_CARS=wagon,police,jeep,rally LOOP_KMH=$K t loop_cars
  LOOP_CARS=cyber LOOP_AIM=2,-2,3.5,-3.5 LOOP_KMH=60,70,80,90,100,110,120 t loop_cars
  LOOP_LIFT=1 LOOP_CARS=cyber,sedan LOOP_KMH=70,80,90,100,110,120,130,140 t loop_cars ) > train/runs/loop2/final-b.txt &
( LOOP_CARS=saloon,van,mini,pickup LOOP_KMH=$K t loop_cars
  LOOP_CARS=roadster,cyber,sedan,muscle,hatch,wagon,police,jeep,rally,saloon,van,mini,pickup LOOP_BACK=60,150 t loop_reach
  LOOP_CARS=roadster LOOP_FANS=0 LOOP_KMH=60,70,80,90,100,110,120,130,140,150 t loop_cars ) > train/runs/loop2/final-c.txt &
wait
echo measured
