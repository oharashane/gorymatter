// D-176: a plot of the town re-made as a day passes, seen from the street.
//   node train/runs/city/film.js PORT OUTDIR X Z
// The server runs with PLAY_TOWN_SKIP (a day passes at that second, as at 4 am) and no state folder
// (`scenes.sh`); X, Z the middle of the first plot due (the server's "next due" line). The page
// joins (gm-name set), pins the sun, and films as OUTDIR/f*.png with times.txt (for
// train/runs/carguns/mp4.sh) from the street beside the plot: the town as it stood, the day passing,
// the new town fetched, baked and swapped in, and a few seconds after. Prints what it saw.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, xs, zs] = process.argv;
const px = parseFloat(xs), pz = parseFloat(zs);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (e) {} });
  const errs = [];
  page.on('pageerror', (e) => { errs.push(e.message); console.log('page error:', e.message); });
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); if (window.__play.sunPin) window.__play.sunPin(1); });
  await sleep(1500);
  const P = (f, a) => page.evaluate(f, a);
  // (from the middle of the street on the plot's street side, along it a little, eye high over a car)
  const bx = Math.round(px / 82) * 82, bz = Math.round(pz / 82) * 82;
  const sx = Math.sign(px - bx) || 1, sz = Math.sign(pz - bz) || 1;
  const cam = [bx + sx * 41 + sx * 6, 9, pz + sz * 30, px, 7, pz];
  await P((c) => window.__play.cam(c), cam);
  let n = 0;
  const t0 = Date.now();
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const frame = async () => { await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) }); fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`); n++; };
  let heard = null, swapped = null;
  for (let k = 0; k < 4000; k++) {
    await frame();
    const t = await P(() => window.__play.town && window.__play.town());
    if (t && heard === null) { heard = (Date.now() - t0) / 1000; console.log('town event', JSON.stringify({ day: t.day, plots: t.plots })); }
    if (t && t.swapped && swapped === null) { swapped = (Date.now() - t0) / 1000; console.log('swapped in', ((t.swapped - t.at) / 1000).toFixed(2), 's after the event'); }
    if (swapped !== null && (Date.now() - t0) / 1000 > swapped + 6) break;
    if ((Date.now() - t0) / 1000 > 240) break;
    await sleep(120);
  }
  console.log(JSON.stringify({ frames: n, heard, swapped, errors: errs }));
  await browser.close();
})();
