#!/bin/bash
# bite5: grippy hands (PLAY_GRIPPY, on unless 0): the tests they are for, then
# bite_today_measured; with "full" also the brief's filters, the town and the bite falls.
#   bite5-grip.sh TAG [full]      (out: train/runs/bite5/grip-TAG-*.txt)
cd ~/gorymatter-worktrees/bite5/crates/play || exit 1
T=../../target/release/deps/play-c790308232e41fdf
O=../../train/runs/bite5/grip-$1
run() { nice -n 19 taskset -c 0-7 $T "$@" --nocapture --test-threads=3 2>&1; }
run --exact tests::bite::a_standing_zombie_lunges_and_bites_after_the_hold gore::tests::a_zombie_bites_with_its_mouth tests::ebike::a_zombie_bites_an_ebike_rider tests::spawnzs::a_spawned_zombie_runs_at_you_and_bites tests::bite::a_zombie_still_pushes_a_player_with_its_body tests::bite::fighting_breaks_the_hold tests::bite::pulling_away_mid_hold_resets_it tests::bite::a_crawler_bites_at_your_feet tests::a_wave_hits_a_zombie_holding_you gore::tests::a_bite_leaves_blood_and_the_body_keeps_it gore::tests::a_bite_in_an_open_jeep_bleeds_too wounds::tests::zombies_bite_in_open_vehicles_not_closed wounds::tests::a_bite_turns_a_player wounds::tests::a_turning_plays_no_gore | grep -E "^(SPAWNZS (city|strong)|LUNGE|PUSH|FIGHT|PULL|CRAWLER|BITE D-88|JEEP)|^test .*(ok|FAILED)$|panicked" > $O-tests.txt
run --exact tests::bite::bite_today_measured --ignored | grep '^MEASURE contact' > $O-today.txt
[ "${2:-}" = full ] || exit 0
run dually comeback sheet_bonnet jeep bite gore wounds ebike spawnzs a_wave_hits_a_zombie_holding_you > $O-filters.txt
BITE_SEEDS=1987,7,42,2026 BITE_SECS=180 run --exact tests::bite::bite_rate_measured --ignored | grep '^BITERATE.*contact' > $O-rate.txt
run --exact gore::tests::bite_fall_measured --ignored | grep '^BITEFALL' > $O-fall.txt
