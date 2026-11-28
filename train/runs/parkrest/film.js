// D-168's parkrest pictures: a sedan on its springs in a turn and over a kerb, before and after.
//   node train/runs/parkrest/film.js PORT OUTDIR
// The server runs with PLAY_BUS_TURN set (`scenes.sh`): at PLAY_BUS_DEMO_AT s a sedan is set down
// in the street and driven. The page finds it as the vehicle that moved furthest in half a second
// (the moving sedan, once the server's clock is past PLAY_BUS_DEMO_AT) and films it SECS s from a camera behind it (CAM_BACK m back, CAM_SIDE m to
// its right, CAM_UP m up, looking at its middle), the sun pinned up. Writes OUTDIR/f*.png and
// times.txt (for train/runs/carguns/mp4.sh).
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const SECS = Number(process.env.SECS || 8);
const BACK = Number(process.env.CAM_BACK || 7), SIDE = Number(process.env.CAM_SIDE || 0), UP = Number(process.env.CAM_UP || 1.4);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 960, height: 540 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'springs'); } catch (e) { /* none */ } document.cookie = 'gm-name=springs; path=/; max-age=86400; SameSite=Lax'; });
  page.on('pageerror', (e) => console.log('pageerror', e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); if (window.__play.sunPin) window.__play.sunPin(1); });
  const P = (f, a) => page.evaluate(f, a);
  const AT = Number(process.env.PLAY_BUS_DEMO_AT || 20);
  const where = () => P(() => window.__play.vehicles().map((v) => (v && v.chassis != null && v.model === 'sedan' ? window.__play.objAt(v.chassis) : null)));
  // the demo's car: once the server's clock is past the demo's start, the sedan that moves furthest in
  // half a second
  for (let i = 0; i < 1200 && (await P(() => window.__play.serverT())) < AT + 2.5; i++) await sleep(250);
  let car = -1;
  for (let i = 0; i < 600 && car < 0; i++) {
    const a = await where();
    await sleep(500);
    const b = await where();
    let best = 0.5;
    a.forEach((p, k) => { const q = b[k]; if (!p || !q) return; const d = Math.hypot(q[0] - p[0], q[2] - p[2]); if (d > best) { best = d; car = k; } });
  }
  console.log(`car ${car}`);
  let n = 0;
  const t0 = Date.now();
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  let last = null;
  const end = Date.now() + SECS * 1000;
  while (Date.now() < end) {
    const at = (await where())[car];
    if (at) {
      // (its heading from how it moved since the last frame, kept when it barely moved)
      if (!last) last = { p: at, f: [0, 1] };
      const d = [at[0] - last.p[0], at[2] - last.p[2]];
      const len = Math.hypot(d[0], d[1]);
      const f = len > 0.05 ? [d[0] / len, d[1] / len] : last.f;
      last = { p: at, f };
      const right = [-f[1], f[0]];
      const eye = [at[0] - f[0] * BACK + right[0] * SIDE, at[1] + UP, at[2] - f[1] * BACK + right[1] * SIDE];
      await P((x) => window.__play.cam(x), [...eye, at[0], at[1] + 0.3, at[2]]);
    }
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    n++;
  }
  await browser.close();
})();
