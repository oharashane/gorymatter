// Carscale's stills: the page 'driver' put at the wheel of the pry demo's car (PLAY_PRY_DEMO, not
// rolled), a second page 'stander' on its feet where the players start, beside it; the driver's
// page sets its camera from outside: front.png (the car and the stander side by side), window.png
// (through the driver's window), low.png (from low at its side, the floor's underside).
//   node train/runs/carscale/size.js PORT OUTDIR
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const open = async (name) => {
    const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
    await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); } catch (e) {} }, name);
    await page.goto(`http://127.0.0.1:${port}/`);
    await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
    await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
    return page;
  };
  const film = await open('driver');
  const P = (f, a) => film.evaluate(f, a);
  const carAt = () => P(() => { const q = window.__play.players()[0]; if (!q || q.eye == null) return null; const o = window.__play.objAt(q.eye); return o ? o.slice(0, 3) : null; });
  let c = null;
  for (let i = 0; i < 300; i++) { c = await carAt(); if (c) break; await sleep(100); }
  await open('stander');
  await sleep(4000);
  c = (await carAt()) || c;
  // (the car 3.6 m to the stander's -x, facing +z: its left flank, the driver's, toward the stander)
  // (c is the driver's eye, some 0.8 m over the ground)
  const stander = [c[0] + 3.6, c[1], c[2]];
  const mid = [(c[0] + stander[0]) / 2, c[1] - 0.3, c[2]];
  const shots = {
    front: [[mid[0] + 0.8, mid[1] + 0.35, mid[2] - 5.5], mid],
    window: [[c[0] + 2.0, c[1] + 0.05, c[2] + 0.3], [c[0], c[1] - 0.3, c[2] + 0.2]],
    low: [[c[0] + 2.2, c[1] - 0.6, c[2] + 0.8], [c[0], c[1] - 0.62, c[2] + 0.2]],
  };
  if (process.env.EXPLORE) {
    for (const [n, d] of Object.entries({ n: [0, 9], s: [0, -9], e: [9, 0], w: [-9, 0] })) {
      shots[`explore-${n}`] = [[mid[0] + d[0], mid[1] + 2.5, mid[2] + d[1]], mid];
    }
  }
  for (const [name, [cam, at]] of Object.entries(shots)) {
    await P((v) => window.__play.cam(v), [...cam, ...at]);
    await sleep(700);
    await film.screenshot({ path: path.join(out, `${name}.png`) });
  }
  console.log(JSON.stringify({ car: c }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
