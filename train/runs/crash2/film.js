// D-171's pictures: a sedan into the crash yard's wall square on (from its driver's side), or bailed
// (VIEW=sidelow or sidetop: the door hit, D-202 step two)
// out of down the race track's straight (following the body that tumbles).
//   node train/runs/crash2/film.js PORT OUTDIR SERVERLOG
// The server runs with PLAY_CRASH_DEMO (`scenes.sh`): a player of its own drives the sedan. The page
// joins as 'film', waits for the demo's line in the server's log, and films OUTDIR/f*.png with
// times.txt (for train/runs/carguns/mp4.sh). Prints where the driver's body was every half second.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, log] = process.argv;
const SECS = Number(process.env.SECS || 8);
const BAIL = process.env.BAIL === '1';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (e) {} });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
  console.log('baked');
  const P = (f, a) => page.evaluate(f, a);
  // the demo's line: its player, where it starts and the way it goes
  let m = null;
  for (let i = 0; i < 1200 && !m; i++) {
    const text = fs.readFileSync(log, 'utf8');
    m = text.match(/crash demo: player (\d+) in a sedan from \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) along \(([-\d.]+), ([-\d.]+)\)/);
    if (!m) await sleep(100);
  }
  if (!m) throw new Error('no crash demo');
  const id = Number(m[1]);
  const start = [Number(m[2]), Number(m[3]), Number(m[4])];
  const way = [Number(m[5]), 0, Number(m[6])];
  // the car's left (its driver's side)
  const left = [way[2], 0, -way[0]];
  console.log('the demo', id, start, way);
  const faceM = (fs.readFileSync(log, 'utf8').match(/the wall's face ([\d.]+) m ahead/) || [])[1];
  const face = faceM ? Number(faceM) : 32.24;
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const t0 = Date.now();
  let n = 0, said = -1;
  let last = null;
  while (Date.now() - t0 < SECS * 1000) {
    const at = await P((id) => { const q = window.__play.players().find((p) => p.id === id); if (!q || q.eye == null) return null; const o = window.__play.objAt(q.eye); return o ? { at: o.slice(0, 3), mode: q.mode } : null; }, id);
    if (at) last = at;
    if (BAIL) {
      const c = last ? last.at : start;
      await P((cam) => window.__play.cam(cam), [c[0] + left[0] * 7 - way[0] * 2, c[1] + 1.8, c[2] + left[2] * 7 - way[2] * 2, c[0] + way[0] * 1.5, c[1] + 0.2, c[2] + way[2] * 1.5]);
    } else {
      // fixed, from the driver's side, the wall at the right of the picture
      const w = [start[0] + way[0] * face, start[1], start[2] + way[2] * face];
      // (the cabin where it stops: its middle 2.4 m short of the wall's face, its seats over it)
      const look = [w[0] - way[0] * 2.6, w[1] + 0.8, w[2] - way[2] * 2.6];
      const far = Number(process.env.FAR || 4.2);
      if (process.env.VIEW === 'sidelow' || process.env.VIEW === 'sidetop') {
        // (D-202 step two, `PLAY_CRASH_SIDE`: the parked car's driver's door at the face, its
        // nose toward the striker's left; low from ahead of its nose, or from above its door)
        const door = [w[0] - left[0] * 0.6, w[1], w[2] - left[2] * 0.6];
        const at = process.env.VIEW === 'sidelow'
          ? [w[0] - way[0] * 1.6 + left[0] * 3.6, w[1] + 1.1, w[2] - way[2] * 1.6 + left[2] * 3.6]
          : [w[0] - way[0] * 0.2 - left[0] * 0.6, w[1] + 6.5, w[2] - way[2] * 0.2 - left[2] * 0.6];
        // (from above it looks where it ends up, pushed on a metre or two)
        const ahead = process.env.VIEW === 'sidelow' ? 0.3 : 1.4;
        const to = [door[0] + way[0] * ahead, w[1] + 0.4, door[2] + way[2] * ahead];
        await P((cam) => window.__play.cam(cam), [at[0], at[1], at[2], to[0], to[1], to[2]]);
      } else if (process.env.VIEW === 'low') {
        // (a low front quarter, the driver's side: the nose round the post from in front)
        const nose = [w[0] - way[0] * 0.8, w[1] + 0.5, w[2] - way[2] * 0.8];
        await P((cam) => window.__play.cam(cam), [w[0] + way[0] * 2.8 + left[0] * 2.6, w[1] + 0.9, w[2] + way[2] * 2.8 + left[2] * 2.6, nose[0], nose[1], nose[2]]);
      } else if (process.env.VIEW === 'top') {
        // (from above the post, a little ahead of it and to the driver's side: the nose round it)
        const nose = [w[0] - way[0] * 0.6, w[1] + 0.4, w[2] - way[2] * 0.6];
        await P((cam) => window.__play.cam(cam), [w[0] + way[0] * 1.6 + left[0] * 1.4, w[1] + 3.4, w[2] + way[2] * 1.6 + left[2] * 1.4, nose[0], nose[1], nose[2]]);
      } else {
        await P((cam) => window.__play.cam(cam), [look[0] + left[0] * far - way[0] * 1.2, look[1] + 1.0, look[2] + left[2] * far - way[2] * 1.2, look[0], look[1] - 0.1, look[2]]);
      }
    }
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    const t = (Date.now() - t0) / 1000;
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${t.toFixed(3)}\n`);
    n++;
    if (Math.floor(t * 2) !== said) {
      said = Math.floor(t * 2);
      console.log(`${(said / 2).toFixed(1)} s:`, last ? `mode ${last.mode} at (${last.at.map((v) => v.toFixed(2)).join(', ')})` : 'none');
    }
  }
  await P(() => window.__play.cam(null));
  console.log(JSON.stringify({ frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
