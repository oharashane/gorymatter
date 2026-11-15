#!/bin/bash
# D-171: every case D-145's loop fix measured, and loop2's cars at their windows, on one build's tests
# (BIN) into OUT: before (master's build) and after.
#   bash train/runs/crash2/loopcases.sh BIN OUT
BIN=$1; OUT=$2
run() { nice -n 19 taskset -c 0-7 $BIN "$@" --nocapture --test-threads=3 2>&1 | grep -E "^(ROADSTER|LOOP |WALL|PVP CRASH|SHOTGUN|CARS|test .* (ok|FAILED)|KNOWN)|panicked|rammed|died in a crash"; }
{
  echo "== tests"
  run the_standing_roadster_comes_round_the_loop_on_its_fans --exact tests::roadster::the_standing_roadster_comes_round_the_loop_on_its_fans
  run tests::roadster::into_the_loop_at_130_it_does_not_blow_up --exact
  run tests::roadster::into_the_loops_lane_out_from_the_side_is_a_real_crash --exact
  run pvp::tests::a_hard_crash_kills_the_driver_and_a_bump_does_not --exact
  run electric::tests::the_cyber_truck_into_a_wall --exact
  run seats::tests::a_passenger_in_a_crash --exact
  echo "== 30 degrees off, from the middle"
  LOOP_ANGLE=30 LOOP_AIM=0 LOOP_KMH=110,130,150 LOOP_FANS=1,0 run loop_window --ignored
  echo "== 20 degrees off from the left side, across its edge 12 m along"
  LOOP_ANGLE=20 LOOP_CROSS=12 LOOP_AIM=4.5 LOOP_KMH=110,130,150 LOOP_FANS=1,0 run loop_window --ignored
  echo "== wall crashes"
  run wall_crashes --ignored
  echo "== wall crashes CRASH_FLAT"
  CRASH_FLAT=1 run wall_crashes --ignored
  echo "== wall crashes RAM_FLOOR"
  RAM_FLOOR=1 run wall_crashes --ignored
  echo "== crashes measured"
  run crashes_measured --ignored
  echo "== the cars at the loop"
  LOOP_CARS=sedan,cyber,muscle LOOP_KMH=70,90,100,110,130,160 run loop_cars --ignored
  LOOP_CARS=mini LOOP_KMH=100,110,120,130,140,150,160 run loop_cars --ignored
} > $OUT 2>&1
