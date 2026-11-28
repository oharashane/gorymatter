// D-186's addition, the film: zombies walking at you over the town's 1 m hills by day, up the west
// street's swell to its crest and down the far side to you (`film.sh` starts the server).
//   node train/runs/slopes/film.js PORT OUTDIR
// The page joins as 'film' (its gm-name) and stands where PLAY_START puts it; the sun is pinned up. The
// camera stands AHEAD m (6) before the nearest zombies toward you and SIDE m (2.5) to its side, UP m
// (0.9) over them, looking back at them; frames to OUTDIR/f*.png with times.txt (robot/encode.sh),
// until a zombie is within NEAR m (2) of you and 3 s more, or SECS (90).
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const SECS = Number(process.env.SECS || 90);
const NEAR = Number(process.env.NEAR || 2), LEAD = Number(process.env.LEAD || 6);
const AHEAD = Number(process.env.AHEAD || 6), SIDE = Number(process.env.SIDE || 2.5), UP = Number(process.env.UP || 0.9);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (e) {} document.cookie = 'gm-name=film; path=/; max-age=86400; SameSite=Lax'; });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
  console.log('baked');
  const P = (f, a) => page.evaluate(f, a);
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const t0 = Date.now();
  // (the camera ahead of the nearest zombies, between them and you and off to one side, low, looking
  // back at them as they come over the crest and down: the parts within LEAD m (6) of the nearest
  // part to you, leaving out your own body's within 0.9 m of your feet; until one is within NEAR m
  // of you (2), then 3 s more)
  let n = 0, until = null, c = null;
  while (Date.now() - t0 < SECS * 1000 && (until === null || Date.now() < until)) {
    const s = await P(() => {
      const f = window.__play.me().feet;
      const ps = window.__play.zombiePartsList().map((p) => ({ ...p, d: Math.hypot(p.x - f[0], p.z - f[2]) })).filter((p) => p.d > 0.9);
      return { f, ps };
    });
    const near = s.ps.length ? Math.min(...s.ps.map((p) => p.d)) : 1e9;
    const lead = s.ps.filter((p) => p.d < near + LEAD);
    if (lead.length) {
      const m = ['x', 'y', 'z'].map((k) => lead.reduce((a, p) => a + p[k], 0) / lead.length);
      c = c === null ? m : c.map((v, i) => v + (m[i] - v) * 0.12);
      // (toward you from them, unit, on the ground; and its right)
      let tx = s.f[0] - c[0], tz = s.f[2] - c[2];
      const tl = Math.hypot(tx, tz) || 1; tx /= tl; tz /= tl;
      const ahead = Math.min(AHEAD, Math.max(2.5, tl - 1));
      await P((cam) => window.__play.cam(cam), [c[0] + tx * ahead + tz * SIDE, c[1] + UP, c[2] + tz * ahead - tx * SIDE, c[0], c[1] - 0.1, c[2]]);
    }
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    n++;
    if (until === null && near < NEAR) until = Date.now() + 3000;
  }
  await P(() => window.__play.cam(null));
  console.log(JSON.stringify({ frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
