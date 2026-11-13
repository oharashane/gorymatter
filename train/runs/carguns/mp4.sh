#!/bin/sh
# Frames from film.js (DIR/f*.png, DIR/times.txt) into OUT.mp4 at their own times.
#   sh train/runs/contraptions/mp4.sh DIR OUT.mp4
DIR=$1; OUT=$2
awk -v d="$DIR" 'NR>1{printf "file f%04d.png\nduration %.3f\n", p, $2-t} {p=$1; t=$2} END{printf "file f%04d.png\n", p}' "$DIR/times.txt" > "$DIR/list.txt"
nice -n 19 ffmpeg -y -loglevel error -f concat -safe 0 -i "$DIR/list.txt" -vf "fps=25,format=yuv420p" -c:v libx264 -crf 23 "$OUT"
