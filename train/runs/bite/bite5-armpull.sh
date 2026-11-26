#!/bin/bash
# bite5: the arms' pull (PLAY_ARM_PULL, ARM_PULL unset), the coordinator's hand fix: the tests it
# is for, the body push, and bite_today_measured's falls.
cd ~/gorymatter-worktrees/bite5/crates/play || exit 1
T=$(ls -t ../../target/release/deps/play-* | grep -E 'play-[0-9a-f]+$' | head -1)
echo "== pull ${PLAY_ARM_PULL:-250}: tests"
nice -n 19 taskset -c 0-7 $T --exact tests::bite::a_standing_zombie_lunges_and_bites_after_the_hold gore::tests::a_zombie_bites_with_its_mouth tests::ebike::a_zombie_bites_an_ebike_rider tests::spawnzs::a_spawned_zombie_runs_at_you_and_bites tests::bite::a_zombie_still_pushes_a_player_with_its_body tests::bite::fighting_breaks_the_hold tests::bite::pulling_away_mid_hold_resets_it tests::bite::a_crawler_bites_at_your_feet tests::a_wave_hits_a_zombie_holding_you --nocapture --test-threads=3 2>&1 | grep -E "^(SPAWNZS|LUNGE|PUSH|FIGHT|PULL|CRAWLER|BITE D-88)|^test .*(ok|FAILED)$|panicked"
echo "== pull ${PLAY_ARM_PULL:-250}: bite_today_measured"
nice -n 19 taskset -c 0-7 $T --exact tests::bite::bite_today_measured --ignored --nocapture --test-threads=3 2>&1 | grep '^MEASURE contact'
