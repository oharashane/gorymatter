#!/bin/bash
# D-171: the crash table (before or after), two processes; $1 names the output.
cd ~/gorymatter-worktrees/crash2
t() { nice -n 19 taskset -c 0-7 ${BIN:-train/runs/crash2/play-test} crashes_table --ignored --nocapture --test-threads=1 2>&1 | grep -E "^CRASH|panicked|^play: (driver|passenger|player)"; }
( CRASH_MODELS=sedan,cyber,bus t ) > train/runs/crash2/$1-a.txt &
( CRASH_MODELS=roadster,trackcar,police CRASH_WALL_ONLY=1 CRASH_KMH=40,50,70,100 t ) > train/runs/crash2/$1-b.txt &
wait
