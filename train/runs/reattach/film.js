// D-205's pictures: the page joins as 'film' (its gm-name), waits for the reattach demo's first line
// in the server's log (`PLAY_REATTACH_DEMO`, reattach.rs) and films the crawler from its side, a
// little above, following its chest (`reattach demo: at`), the limb kept in the frame; writes
// OUTDIR/f*.png and times.txt for train/runs/carguns/mp4.sh.
//   node train/runs/reattach/film.js PORT OUTDIR SERVERLOG    (SECS, FAR, LIFT, FOV)
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, log] = process.argv;
const SECS = Number(process.env.SECS || 45);
const FAR = Number(process.env.FAR || 2.6), LIFT = Number(process.env.LIFT || 1.6), FOV = Number(process.env.FOV || 45);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (e) {} });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; });
  const P = (f, a) => page.evaluate(f, a);
  const pat = /reattach demo: \w+: zombie at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) facing \(([-\d.]+), ([-\d.]+)\); limb at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)/;
  let m = null;
  for (let i = 0; i < 1200 && !m; i++) {
    m = fs.readFileSync(log, 'utf8').match(pat);
    if (!m) await sleep(100);
  }
  if (!m) throw new Error('no reattach demo line');
  const n = (i) => Number(m[i]);
  const way = [n(4), 0, n(5)];
  // (from the side the limb lies on, square across the zombie's way: the swordsman's right is look x up)
  const right = [-way[2], 0, way[0]];
  const limb = [n(6), n(7), n(8)], z0 = [n(1), n(2), n(3)];
  const side = Math.sign((limb[0] - z0[0]) * right[0] + (limb[2] - z0[2]) * right[2]) || 1;
  let at = [(z0[0] + limb[0]) / 2, z0[1], (z0[2] + limb[2]) / 2];
  const camAt = (c) => [c[0] + right[0] * FAR * side, c[1] + LIFT, c[2] + right[2] * FAR * side, c[0], c[1] + 0.1, c[2], 0, 1, 0, FOV];
  const follow = () => {
    const all = [...fs.readFileSync(log, 'utf8').matchAll(/reattach demo: at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)/g)];
    if (!all.length) return;
    const a = all[all.length - 1];
    const c = [Number(a[1]), Number(a[2]), Number(a[3])];
    // (eased toward the chest, so the camera does not jump)
    at = at.map((v, i) => v + (c[i] - v) * 0.15);
  };
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const t0 = Date.now();
  let k = 0;
  while (Date.now() - t0 < SECS * 1000) {
    follow();
    await P((c) => window.__play.cam(c), camAt(at));
    const f = path.join(out, `f${String(k).padStart(4, '0')}.png`);
    await page.screenshot({ path: f });
    fs.appendFileSync(path.join(out, 'times.txt'), `${k} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    k++;
  }
  await P(() => window.__play.cam(null));
  console.log(JSON.stringify({ frames: k, errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
