#!/bin/bash
# bite5: in the game, contact alone (the walk's 50-degree lunge) and with round two's pick
# (PLAY_BITE_POLICY): the failing tests' lines, bite_today_measured, bite_rate_measured on the four
# seeds. One measure at a time, three threads, cores 0-7, nice 19.
cd ~/gorymatter-worktrees/bite5/crates/play || exit 1
T=$(ls -t ../../target/release/deps/play-* | grep -E 'play-[0-9a-f]+$' | head -1)
POL=${POL:-policies/city-zombie/bite-r2a.gmpl}
run() { nice -n 19 taskset -c 0-7 $T "$@" --nocapture --test-threads=3 2>&1; }
for mode in contact learned; do
  if [ $mode = learned ]; then export PLAY_BITE_POLICY=$POL; else unset PLAY_BITE_POLICY; fi
  echo "== $mode: the failing tests' lines"
  run --exact tests::bite::a_standing_zombie_lunges_and_bites_after_the_hold tests::spawnzs::a_spawned_zombie_runs_at_you_and_bites tests::bite::a_zombie_still_pushes_a_player_with_its_body tests::bite::fighting_breaks_the_hold tests::a_wave_hits_a_zombie_holding_you | grep -E "^(LUNGE|SPAWNZS|PUSH|FIGHT|WAVE)|panicked|^test .*(ok|FAILED)$" 
  echo "== $mode: bite_today_measured"
  run --exact tests::bite::bite_today_measured --ignored | grep '^MEASURE'
done
for mode in contact learned; do
  if [ $mode = learned ]; then export PLAY_BITE_POLICY=$POL; else unset PLAY_BITE_POLICY; fi
  echo "== $mode: bite_rate_measured, four seeds, 180 s"
  BITE_SEEDS=1987,7,42,2026 BITE_SECS=180 run --exact tests::bite::bite_rate_measured --ignored | grep '^BITERATE'
done
