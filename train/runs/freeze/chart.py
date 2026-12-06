# The freeze diagnosis: a run's census (`census {json}` lines of a play server's output) as one
# small PNG: awake bodies by kind over the world's time. Lines, one axis, direct labels.
#   train/.venv/bin/python train/runs/freeze/chart.py OUT.log OUT.png "title"
import json, sys
from PIL import Image, ImageDraw, ImageFont

log, out, title = sys.argv[1], sys.argv[2], sys.argv[3]
rows = [json.loads(l[7:]) for l in open(log) if l.startswith('census {')]
if not rows:
    # (a build with no census, or the journal: its own half-minute lines, the awake only;
    # `HH:MM:SS step bodies awake` or the server's own line)
    import re
    k = 0
    for l in open(log):
        m = re.search(r'([0-9.]+) ms a step over the last 30 s.* ([0-9]+) awake', l)
        if m:
            k += 1
            rows.append({'t': k * 30.0, 'awake': int(m.group(2)), 'kinds': {'other': [int(m.group(2)), 0]}})
    GROUPS_ONLY_ALL = True
else:
    GROUPS_ONLY_ALL = False
GROUPS = [('vehicle parts', '#257de0', lambda k: k.startswith('veh')),
          ('zombies and pieces', '#f47230', lambda k: k.startswith('zombie') or k.startswith('corpse')),
          ('spiders', '#00b894', lambda k: k.startswith('spider')),
          ('lamp posts, things, debris', '#f2a600', lambda k: k.startswith(('lamp', 'thing', 'debris', 'barrel', 'manhole'))),
          ('everything else', '#ee7fac', None)]
series = {g[0]: [] for g in GROUPS}
ts, total = [], []
for r in rows:
    left = r['awake']
    for name, _, f in GROUPS[:-1]:
        n = sum(v[0] for k, v in r['kinds'].items() if f(k))
        series[name].append(n); left -= n
    series['everything else'].append(left)
    ts.append(r['t'] / 60); total.append(r['awake'])
W, H, L, R, T, B = 900, 460, 62, 215, 52, 46
im = Image.new('RGB', (W, H), '#ffffff'); d = ImageDraw.Draw(im)
F = lambda s, b=False: ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans%s.ttf' % ('-Bold' if b else ''), s)
tmax = max(ts) if ts else 1; ymax = max(1000, (max(total) // 500 + 1) * 500)
X = lambda t: L + (W - L - R) * t / tmax
Y = lambda v: H - B - (H - T - B) * v / ymax
d.text((L, 14), title, fill='#1f1f1f', font=F(15, True))
for v in range(0, ymax + 1, 500 if ymax <= 4000 else 1000):
    d.line([(L, Y(v)), (W - R, Y(v))], fill='#e6e6e6', width=1)
    d.text((L - 8, Y(v)), str(v), fill='#6b6b6b', font=F(11), anchor='rm')
step = 30 if tmax > 90 else 10
for t in range(0, int(tmax) + 1, step):
    d.text((X(t), H - B + 8), str(t), fill='#6b6b6b', font=F(11), anchor='mt')
d.text(((L + W - R) / 2, H - 16), 'minutes of the world', fill='#6b6b6b', font=F(11), anchor='mm')
d.text((L - 50, T - 18), 'awake bodies', fill='#6b6b6b', font=F(11))
d.line([(X(t), Y(v)) for t, v in zip(ts, total)], fill='#257de0' if GROUPS_ONLY_ALL else '#b8b8b8', width=2 if GROUPS_ONLY_ALL else 1)
ends = []
for name, col, _ in ([] if GROUPS_ONLY_ALL else GROUPS):
    d.line([(X(t), Y(v)) for t, v in zip(ts, series[name])], fill=col, width=2, joint='curve')
    ends.append([Y(series[name][-1]), name, col, series[name][-1]])
ends.append([Y(total[-1]), 'all awake' if GROUPS_ONLY_ALL else 'all awake (thin grey)', '#257de0' if GROUPS_ONLY_ALL else '#b8b8b8', total[-1]])
ends.sort()
for i in range(1, len(ends)):  # labels kept apart
    ends[i][0] = max(ends[i][0], ends[i - 1][0] + 15)
over = ends[-1][0] - (H - B)
if over > 0:
    for e in ends: e[0] -= over
for y, name, col, v in ends:
    d.rectangle([W - R + 8, y - 4, W - R + 16, y + 4], fill=col)
    d.text((W - R + 22, y), '%s %d' % (name, v), fill='#1f1f1f', font=F(11), anchor='lm')
im.save(out)
print(out, len(rows), 'rows')
