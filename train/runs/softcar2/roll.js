// D-202 step two's pictures: the softcar lab's roll in game (`PLAY_PRY_DEMO`, `PLAY_PRY_ROLL=0,5,13.4`:
// thrown sideways at 30 mph rolling 5 rad/s), filmed from outside by a second page.
//   node train/runs/softcar2/roll.js PORT OUTDIR   (VIEW=low|top, SECS)
// The page ('film') is put at the wheel and rolled, its camera following the car from outside at a
// fixed offset in the world; it writes OUTDIR/f*.png and times.txt (train/runs/carguns/mp4.sh).
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const SECS = Number(process.env.SECS || 9);
const VIEW = process.env.VIEW || 'low';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const open = async (name) => {
    const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
    await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); } catch (e) {} }, name);
    const errs = [];
    page.on('pageerror', (e) => errs.push(e.message));
    await page.goto(`http://127.0.0.1:${port}/`);
    await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
    await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
    return { page, errs };
  };
  // (one page: put at the wheel and rolled, its camera set from outside; a second page baked too
  // late to see the roll)
  const film = await open('film');
  const driver = { errs: [] };
  const P = (f, a) => film.page.evaluate(f, a);
  // the driver's body: where the car is
  const carAt = () => P(() => { const q = window.__play.players()[0]; if (!q || q.eye == null) return null; const o = window.__play.objAt(q.eye); return o ? o.slice(0, 3) : null; });
  let c = null;
  for (let i = 0; i < 300; i++) { c = await carAt(); if (c) break; await sleep(100); }
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const t0 = Date.now();
  let n = 0;
  let last = c;
  while (Date.now() - t0 < SECS * 1000) {
    const now = await carAt();
    if (now) last = now;
    if (last) {
      // (it slides toward -x rolling about its length, +z: seen from ahead of it, a little to the
      // side it goes; or from above)
      const cam = VIEW === 'top'
        ? [last[0] - 1.5, last[1] + 7.5, last[2] + 4.0]
        : [last[0] - 3.0, last[1] + 1.4, last[2] + 7.5];
      await P((v) => window.__play.cam(v), [...cam, last[0], last[1] - 0.3, last[2]]);
    }
    await film.page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    n++;
  }
  console.log(JSON.stringify({ frames: n, errs: film.errs.concat(driver.errs) }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
