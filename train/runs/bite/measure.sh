#!/bin/bash
# The morning after the bite's night (launch.sh): its pick (picks.txt's third line, the better of
# the two runs' picks, or BITE.gmpl) as the game's learned bite (`PLAY_BITE_POLICY`, D-185), in
# the lab and in the game. By day, within the machine's rules: nice 19, three threads, cores 0-7.
# Writes measure-<stamp>.txt here.
#
#   /home/shane/gorymatter-worktrees/bite2/train/runs/bite/measure.sh [BITE.gmpl]
#
# - The lab, 20 episodes of each target (`lab policy FILE bite`, LAB_BITE_KIND): bitten of 20 by
#   contact, seconds to the first bite, stayed up.
# - The game, play's `bite_today_measured`: a zombie 2.5 m off a player standing still, five ways
#   round, side on and facing it, 15 s each; a crawler; one lying at their feet. Today's rule's
#   lines and the contact bite's with the learned bite on (today's rule bit 10 of 10; the walk's
#   lunge, 50 degrees, 8 of 10).
# - The game, `bite_rate_measured` on the four seeds (1987, 7, 42, 2026): the horde of 24 against
#   one player, 180 s, bites a minute, today's rule against the contact bite with the learned
#   bite on (today 29.7 on average; the walk's lunge 17.0).
# - The eight bite tests D-185 left failing, with the learned bite on: pass or fail each.

set -u
ROOT=/home/shane/gorymatter-worktrees/bite2
OUT=$ROOT/train/runs/bite
cd "$ROOT" || exit 1
export GORYMATTER_ROOT=$ROOT
pick=${1:-$(sed -n 3p "$OUT/picks.txt" 2>/dev/null)}
[ -n "$pick" ] || { echo "no pick: give BITE.gmpl" >&2; exit 1; }
pick=${pick#$ROOT/}
stamp=$(date +%Y%m%d-%H%M)
txt=$OUT/measure-$stamp.txt
L=$ROOT/target/release/lab
T=$(CARGO_BUILD_JOBS=3 nice -n 19 taskset -c 0-7 cargo test -p play --release --no-run 2>&1 \
  | grep -o "target/release/deps/play-[0-9a-f]*" | tail -1)
[ -n "$T" ] || { echo "play's tests do not build" >&2; exit 1; }
echo "The learned bite in the lab and the game, $(date '+%F %H:%M'): $pick" > "$txt"
echo "== the lab" >> "$txt"
for k in standing jeep bike window lying; do
  env LAB_BITE_KIND=$k nice -n 19 taskset -c 0-7 "$L" policy "$pick" bite 2>&1 \
    | grep '^bite, 20' >> "$txt"
done
cd crates/play || exit 1
echo "== the game: bite_today_measured, the learned bite on" >> "$txt"
env PLAY_BITE_POLICY="$pick" nice -n 19 taskset -c 0-7 "$ROOT/$T" --exact \
  tests::bite::bite_today_measured --ignored --nocapture --test-threads=3 2>&1 \
  | grep '^MEASURE' >> "$txt"
echo "== the game: bite_rate_measured, four seeds, the learned bite on" >> "$txt"
env PLAY_BITE_POLICY="$pick" BITE_SEEDS=1987,7,42,2026 BITE_SECS=180 nice -n 19 \
  taskset -c 0-7 "$ROOT/$T" --exact tests::bite::bite_rate_measured --ignored --nocapture \
  --test-threads=1 2>&1 | grep '^BITERATE' >> "$txt"
echo "== the game: the eight bite tests, the learned bite on" >> "$txt"
env PLAY_BITE_POLICY="$pick" nice -n 19 taskset -c 0-7 "$ROOT/$T" --exact \
  gore::tests::a_bite_in_an_open_jeep_bleeds_too gore::tests::a_zombie_bites_with_its_mouth \
  tests::a_wave_hits_a_zombie_holding_you tests::ebike::a_zombie_bites_an_ebike_rider \
  wounds::tests::zombies_bite_in_open_vehicles_not_closed \
  windows::tests::a_zombie_breaks_a_sedan_window_and_bites \
  tests::bite::a_standing_zombie_lunges_and_bites_after_the_hold \
  tests::bite::pulling_away_mid_hold_resets_it --test-threads=3 2>&1 \
  | grep -E '^test .* (ok|FAILED)$|^test result' >> "$txt"
cat "$txt"
