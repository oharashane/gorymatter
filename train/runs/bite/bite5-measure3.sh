#!/bin/bash
# bite5: the learned bite's picks compared on the same set, this build (the arms' pull on), one
# at a time, three threads, cores 0-7, nice 19:
#   bite5-measure3.sh NAME=POLICY [NAME=POLICY ...]
# For each: the lab (20 episodes of each target), the brief's filters with --nocapture lines,
# bite_today_measured, bite_rate_measured on the four seeds. Out: train/runs/bite5/m3-NAME-*.txt
cd ~/gorymatter-worktrees/bite5 || exit 1
OUT=train/runs/bite5
T=$(ls -t target/release/deps/play-* | grep -E 'play-[0-9a-f]+$' | head -1)
for arg in "$@"; do
  name=${arg%%=*}; pol=${arg#*=}
  : > $OUT/m3-$name-lab.txt
  for k in standing jeep bike window lying; do
    LAB_BITE_KIND=$k nice -n 19 taskset -c 0-7 target/release/lab policy "$pol" bite 2>&1 | grep '^bite, 20' >> $OUT/m3-$name-lab.txt
  done
  cd crates/play
  export PLAY_BITE_POLICY=$pol
  nice -n 19 taskset -c 0-7 ../../$T dually comeback sheet_bonnet jeep bite gore wounds ebike spawnzs a_wave_hits_a_zombie_holding_you --test-threads=3 --nocapture > ../../$OUT/m3-$name-filters.txt 2>&1
  nice -n 19 taskset -c 0-7 ../../$T --exact tests::bite::bite_today_measured --ignored --nocapture --test-threads=3 2>&1 | grep '^MEASURE contact' > ../../$OUT/m3-$name-today.txt
  BITE_SEEDS=1987,7,42,2026 BITE_SECS=180 nice -n 19 taskset -c 0-7 ../../$T --exact tests::bite::bite_rate_measured --ignored --nocapture --test-threads=3 2>&1 | grep '^BITERATE.*contact' > ../../$OUT/m3-$name-rate.txt
  unset PLAY_BITE_POLICY
  cd ../..
done
