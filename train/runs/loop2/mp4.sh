#!/bin/bash
# D-134: a folder of film.js frames (f*.png, times.txt) to an MP4 at the frames' own server times.
#   train/runs/heli/mp4.sh FRAMES OUT.mp4
set -e
d=$1; out=$2
awk -v d="$d" 'NR>1 { printf "file f%04d.png\nduration %.3f\n", prev, $2 - t } { prev = $1; t = $2 } END { printf "file f%04d.png\n", prev }' "$d/times.txt" > "$d/list.txt"
nice -n 19 /usr/bin/ffmpeg -y -loglevel error -f concat -safe 0 -i "$d/list.txt" -vf "fps=30,format=yuv420p" -c:v libx264 -crf 22 "$out"
echo "$out: $(awk 'END{print NR}' "$d/times.txt") frames"
