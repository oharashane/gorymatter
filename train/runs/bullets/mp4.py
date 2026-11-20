#!/usr/bin/env python3
"""D-198's films: frames from film.js (DIR/f*.png, DIR/times.txt, DIR/captions.txt: frame, the round
ends the page had shown by then, caption) into OUT.mp4 at their own times, each frame's caption written in its top
left corner, and the frame just after the first round's end showed held `HOLD` s longer.
    python3 train/runs/bullets/mp4.py DIR OUT.mp4 [HOLD]"""
import os
import subprocess
import sys

from PIL import Image, ImageDraw, ImageFont

d, out = sys.argv[1], sys.argv[2]
hold = float(sys.argv[3]) if len(sys.argv) > 3 else 1.0
times = [line.split() for line in open(os.path.join(d, 'times.txt')) if line.strip()]
caps = {}
for line in open(os.path.join(d, 'captions.txt')):
    parts = line.rstrip('\n').split('\t')
    if len(parts) >= 3:
        caps[int(parts[0])] = (int(parts[1] or 0), parts[2])
font = ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf', 30)
cd = os.path.join(d, 'cap')
os.makedirs(cd, exist_ok=True)
# (the frame two after a round's end first showed on the page: its sparks spread)
fx = [int(i) for i, _ in times if caps.get(int(i), (0, ''))[0] > 0]
most = min(fx[0] + 2, int(times[-1][0])) if fx else -1
lines = []
for k, (i, t) in enumerate(times):
    i = int(i)
    im = Image.open(os.path.join(d, 'f%04d.png' % i)).convert('RGB')
    text = caps.get(i, (0, ''))[1]
    if text:
        dr = ImageDraw.Draw(im)
        box = dr.textbbox((18, 14), text, font=font)
        dr.rectangle((box[0] - 10, box[1] - 8, box[2] + 10, box[3] + 8), fill=(0, 0, 0))
        dr.text((18, 14), text, font=font, fill=(255, 255, 255))
    name = 'c%04d.png' % i
    im.save(os.path.join(cd, name))
    nxt = float(times[k + 1][1]) if k + 1 < len(times) else float(t) + 0.1
    dur = nxt - float(t) + (hold if i == most else 0.0)
    # (a frame captioned as shown fast lasts that much less)
    if '4x fast' in text:
        dur /= 4.0
    lines.append("file '%s'\nduration %.3f\n" % (name, dur))
lines.append("file 'c%04d.png'\n" % int(times[-1][0]))
open(os.path.join(cd, 'list.txt'), 'w').write(''.join(lines))
subprocess.run(['nice', '-n', '19', 'ffmpeg', '-y', '-loglevel', 'error', '-f', 'concat', '-safe', '0',
                '-i', os.path.join(cd, 'list.txt'), '-vf', 'fps=25,format=yuv420p', '-c:v', 'libx264',
                '-crf', '22', out], check=True)
print('held frame', most, 'for', hold, 's more')
