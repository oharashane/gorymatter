#!/bin/bash
# D-171: build play's tests and keep a copy of the binary (train/runs/crash2/play-test), so a long run
# goes on with the build it started with while the sources change.
cd ~/gorymatter-worktrees/crash2
out=$(CARGO_BUILD_JOBS=3 nice -n 19 taskset -c 0-7 cargo test -p play --release --no-run 2>&1)
echo "$out" | grep -E "^error" -A 10
exe=$(echo "$out" | grep -oE "target/release/deps/play-[0-9a-f]+" | tail -1)
[ -n "$exe" ] && cp "$exe" train/runs/crash2/play-test.new && mv train/runs/crash2/play-test.new train/runs/crash2/play-test && echo "kept $exe"
