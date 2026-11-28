// D-179's picture: a player sneaks (C) past a zombie facing away, unnoticed, goes back to a parked
// sedan's door, opens it and lets it swing shut; the slam turns the zombie (`PLAY_EARS_DEMO`).
//   node train/runs/ears/film.js PORT OUTDIR SERVERLOG
// The page joins as 'film' (its gm-name), waits for the demo's line in the server's log, and films
// OUTDIR/f*.png with times.txt (for train/runs/carguns/mp4.sh) from above and behind the zombie.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, log] = process.argv;
const SECS = Number(process.env.SECS || 30);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (e) {} document.cookie = 'gm-name=film; path=/; max-age=86400; SameSite=Lax'; });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); });
  console.log('baked');
  const P = (f, a) => page.evaluate(f, a);
  let m = null;
  for (let i = 0; i < 1200 && !m; i++) {
    m = fs.readFileSync(log, 'utf8').match(/ears demo: zombie at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) facing \(([-\d.]+), ([-\d.]+)\); car at \(([-\d.]+), ([-\d.]+)\)/);
    if (!m) await sleep(100);
  }
  if (!m) throw new Error('no ears demo');
  const z = [Number(m[1]), Number(m[2]), Number(m[3])];
  const way = [Number(m[4]), 0, Number(m[5])];
  const car = [Number(m[6]), z[1], Number(m[7])];
  const left = [way[2], 0, -way[0]];
  // (between the zombie and the car, seen from the zombie's right and above)
  const mid = [(z[0] + car[0]) / 2, z[1] + 0.8, (z[2] + car[2]) / 2];
  const far = Number(process.env.FAR || 17);
  await P((cam) => window.__play.cam(cam), [mid[0] - left[0] * far + way[0] * 4, mid[1] + 11, mid[2] - left[2] * far + way[2] * 4, mid[0], mid[1], mid[2]]);
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const t0 = Date.now();
  let n = 0;
  while (Date.now() - t0 < SECS * 1000) {
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    const t = (Date.now() - t0) / 1000;
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${t.toFixed(3)}\n`);
    n++;
  }
  await P(() => window.__play.cam(null));
  console.log(JSON.stringify({ frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
