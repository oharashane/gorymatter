// D-201's films: a learned driver on one road piece, in the game's own page. The server runs with
// PLAY_DRIVE_DEMO=PIECE,MODEL,POLICY (`scenes.sh`), its town the piece alone; the driver sets off
// 3 s after this page joins.
//   node train/runs/learndrive/film.js PORT OUTDIR SLOT [SECS]
// A camera follows the vehicle in slot SLOT from behind and above (CAM_BACK m back along its way,
// CAM_UP up, looking CAM_AHEAD m ahead of it), frames for SECS s (40) or until it has stood still
// STILL_SECS (15) after moving; OUTDIR/f*.png and times.txt for train/runs/carguns/mp4.sh. Page errors are
// printed at the end ("errors []" when clean). The sun pinned up.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, slotArg, secsArg] = process.argv;
const SLOT = Number(slotArg);
const SECS = Number(secsArg || 40);
const STILL_MS = Number(process.env.STILL_SECS || 15) * 1000;
const BACK = Number(process.env.CAM_BACK || 13), UP = Number(process.env.CAM_UP || 7), AHEAD = Number(process.env.CAM_AHEAD || 8);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'drivefilm'); } catch (e) { /* none */ } document.cookie = 'gm-name=drivefilm; path=/; max-age=86400; SameSite=Lax'; });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); if (window.__play.sunPin) window.__play.sunPin(1); });
  const P = (f, a) => page.evaluate(f, a);
  const at = () => P((s) => { const v = window.__play.vehicles()[s]; return v && v.chassis != null ? window.__play.objAt(v.chassis) : null; }, SLOT);
  let n = 0;
  const t0 = Date.now();
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  let last = null, way = null, moved = false, stillSince = null;
  while ((Date.now() - t0) / 1000 < SECS) {
    const p = await at();
    if (p) {
      if (last) {
        const d = [p[0] - last[0], p[2] - last[2]];
        const l = Math.hypot(d[0], d[1]);
        if (l > 0.05) {
          const u = [d[0] / l, d[1] / l];
          way = way ? [way[0] * 0.85 + u[0] * 0.15, way[1] * 0.85 + u[1] * 0.15] : u;
          moved = true;
          stillSince = null;
        } else if (moved && stillSince == null) stillSince = Date.now();
      }
      last = p;
      const w = way || [0, 1];
      const wl = Math.hypot(w[0], w[1]) || 1;
      const u = [w[0] / wl, w[1] / wl];
      await P((x) => window.__play.cam(x), [p[0] - u[0] * BACK, p[1] + UP, p[2] - u[1] * BACK, p[0] + u[0] * AHEAD, p[1], p[2] + u[1] * AHEAD]);
    }
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    n++;
    if (stillSince && Date.now() - stillSince > STILL_MS) break;
    await sleep(10);
  }
  console.log(`frames ${n} errors ${JSON.stringify(errs)}`);
  await browser.close();
})();
