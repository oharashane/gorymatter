#!/bin/bash
# bite5: the six bite tests failing both ways, traced (BITE_TRACE), contact alone and learned.
cd ~/gorymatter-worktrees/bite5/crates/play || exit 1
T=$(ls -t ../../target/release/deps/play-* | grep -E 'play-[0-9a-f]+$' | head -1)
OUT=../../train/runs/bite5/trace
mkdir -p $OUT
n=0
for mode in contact learned; do
  if [ $mode = learned ]; then export PLAY_BITE_POLICY=policies/city-zombie/bite-r2a.gmpl; else unset PLAY_BITE_POLICY; fi
  for t in gore::tests::a_bite_in_an_open_jeep_bleeds_too gore::tests::a_zombie_bites_with_its_mouth tests::ebike::a_zombie_bites_an_ebike_rider wounds::tests::zombies_bite_in_open_vehicles_not_closed windows::tests::a_zombie_breaks_a_sedan_window_and_bites tests::bite::a_standing_zombie_lunges_and_bites_after_the_hold; do
    BITE_TRACE=1 nice -n 19 taskset -c 0-7 $T --exact $t --nocapture --test-threads=1 > $OUT/$mode-${t##*::}.txt 2>&1 &
    n=$((n + 1)); [ $((n % 3)) = 0 ] && wait
  done
  wait
done
