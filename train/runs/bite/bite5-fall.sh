#!/bin/bash
# bite5: D-186's bite falls and get-ups (gore's bite_fall_measured), contact alone and with round two's pick.
cd ~/gorymatter-worktrees/bite5/crates/play || exit 1
until [ $(grep -c "^BITERATE" ../../train/runs/bite5/measures.txt) -ge 16 ]; do sleep 30; done
T=$(ls -t ../../target/release/deps/play-* | grep -E 'play-[0-9a-f]+$' | head -1)
for mode in contact learned; do
  if [ $mode = learned ]; then export PLAY_BITE_POLICY=${POL:-policies/city-zombie/bite-r2a.gmpl}; else unset PLAY_BITE_POLICY; fi
  echo "== $mode: bite_fall_measured"
  nice -n 19 taskset -c 0-7 $T --exact gore::tests::bite_fall_measured --ignored --nocapture --test-threads=3 2>&1 | grep '^BITEFALL'
done
