// D-209's pictures (from D-208's film.js): the page joins as 'film' (its gm-name), waits for the moves demo's first
// line in the server's log, and films OUTDIR/f*.png with times.txt (for train/runs/carguns/mp4.sh),
// its camera following the spider from its side (the server says where it is each second).
//   SCENE=crate node train/runs/spidermoves/film.js PORT OUTDIR SERVERLOG
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, log] = process.argv;
const SCENE = process.env.SCENE || 'crate';
const SECS = Number(process.env.SECS || 30);
// (the camera looks this far over the spider: LOOKUP, m, for a toss's flight)
const LOOKUP = Number(process.env.LOOKUP || 0);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
const num = (s) => s.split(',').map(Number);
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  // (a phone's screen when PHONE is set: 390 by 844 at three pixels to the point)
  const page = await browser.newPage(process.env.PHONE ? { viewport: { width: 390, height: 844 }, deviceScaleFactor: 3 } : { viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (e) {} document.cookie = 'gm-name=film; path=/; max-age=86400; SameSite=Lax'; });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; });
  console.log('baked');
  let first = null;
  for (let i = 0; i < 1500 && !first; i++) {
    first = fs.readFileSync(log, "utf8").match(/moves demo: [a-z]+: spider at .*/);
    if (!first) await sleep(100);
  }
  if (!first) throw new Error('no moves demo');
  console.log(first[0]);
  const at = () => {
    const all = [...fs.readFileSync(log, 'utf8').matchAll(/moves demo: [\d.]+ s: spider at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)/g)];
    const m = all[all.length - 1];
    return m ? [Number(m[1]), Number(m[2]), Number(m[3])] : null;
  };
  const s0 = first[0].match(/spider at \(([-\d.]+), ([-\d.]+)(?:, ([-\d.]+))?\)/);
  let target = [Number(s0[1]), s0[3] ? Number(s0[2]) : 0.7, Number(s0[3] || s0[2])];
  // (where the camera stands from the spider: beside and above, by scene)
  let off = { bite: [1.1, 1.5, -3.6], eyes: [0, 0.4, -5.5], sedan: [-6, 4.5, -6], climb: [7, 2.5, -6], carfar: [-6, 4.5, -6], pull: [-6, 4.5, -6], door: [6.5, 5.5, -10] }[SCENE] || [3.0, 9.0, -3.5];
  if (SCENE === 'eyes') target = [target[0], target[1] - 0.1, target[2]];
  if (SCENE === 'wall') {
    const w = first[0].match(/looking \(([-\d.]+), ([-\d.]+)\)/);
    const look = [Number(w[1]), 0, Number(w[2])];
    off = [look[0] * 11 + look[2] * 4, 3, look[2] * 11 - look[0] * 4];
  }
  if (SCENE === 'climbtown') {
    // (behind it and off to its side, looking at the wall it climbs)
    const w = first[0].match(/looking \(([-\d.]+), ([-\d.]+)\)/);
    const look = [Number(w[1]), 0, Number(w[2])];
    const side = [look[2], 0, -look[0]];
    off = [-look[0] * 4 + side[0] * 8, 1.2, -look[2] * 4 + side[2] * 8];
    await sleep(1000);
  }
  if (process.env.OFF) off = num(process.env.OFF);
  const cam = target.slice();
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const t0 = Date.now();
  let n = 0;
  while (Date.now() - t0 < SECS * 1000) {
    const p = at();
    if (p) target = p;
    // (the door scene: the car and the spider both in the picture, looked at between them)
    if (SCENE === 'door' && p) {
      const cars = [...fs.readFileSync(log, 'utf8').matchAll(/car at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)/g)];
      const c = cars[cars.length - 1];
      if (c) target = [(p[0] + 2 * Number(c[1])) / 3, 0.8, (p[2] + 2 * Number(c[3])) / 3];
    }
    for (let k = 0; k < 3; k++) cam[k] += (target[k] - cam[k]) * 0.15;
    await page.evaluate((c) => window.__play.cam(c), [cam[0] + off[0], Math.max(cam[1] + off[1], 0.6), cam[2] + off[2], cam[0], cam[1] + LOOKUP, cam[2]]);
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    n++;
  }
  await page.evaluate(() => window.__play.cam(null));
  console.log(JSON.stringify({ frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
