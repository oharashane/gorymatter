#!/bin/bash
# bite5: the eight tests D-185 left failing, tests::bite, and spawnzs; contact alone and with the learned bite.
cd ~/gorymatter-worktrees/bite5/crates/play || exit 1
T=$(ls -t ../../target/release/deps/play-* | grep -E 'play-[0-9a-f]+$' | head -1)
EIGHT="gore::tests::a_bite_in_an_open_jeep_bleeds_too gore::tests::a_zombie_bites_with_its_mouth tests::a_wave_hits_a_zombie_holding_you tests::ebike::a_zombie_bites_an_ebike_rider wounds::tests::zombies_bite_in_open_vehicles_not_closed windows::tests::a_zombie_breaks_a_sedan_window_and_bites tests::bite::a_standing_zombie_lunges_and_bites_after_the_hold tests::bite::pulling_away_mid_hold_resets_it"
for mode in contact learned; do
  if [ $mode = learned ]; then export PLAY_BITE_POLICY=policies/city-zombie/bite-r2a.gmpl; else unset PLAY_BITE_POLICY; fi
  echo "== $mode: the eight"
  nice -n 19 taskset -c 0-7 $T --exact $EIGHT --test-threads=3 2>&1 | grep -E '^test .* (ok|FAILED)$|^test result|panicked|assert' 
  echo "== $mode: tests::bite and spawnzs"
  nice -n 19 taskset -c 0-7 $T tests::bite:: tests::spawnzs:: --test-threads=3 2>&1 | grep -E '^test .* (ok|FAILED)$|^test result|panicked'
done
