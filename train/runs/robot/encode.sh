#!/bin/sh
# D-154: frames taken at their own times (DIR/f*.png, DIR/times.txt: frame, second) into an MP4.
#   train/runs/robot/encode.sh DIR OUT.mp4 [FROM_S TO_S]
set -e
dir=$1; out=$2; from=${3:--1000}; to=${4:-100000}
list=$(mktemp)
awk -v d="$dir" -v a="$from" -v b="$to" '$2>=a && $2<=b { if (n) printf "duration %.3f\n", $2-t >> "'"$list"'"; printf "file %s/f%04d.png\n", d, $1 >> "'"$list"'"; t=$2; n++ } END { printf "duration 0.1\n" >> "'"$list"'" }' "$dir/times.txt"
ffmpeg -y -loglevel error -f concat -safe 0 -i "$list" -vf "fps=30,scale=1280:720,format=yuv420p" -c:v libx264 -crf 22 -movflags +faststart "$out"
rm -f "$list"
