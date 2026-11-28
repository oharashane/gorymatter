// D-154: what the robot drivers cost the page. node train/runs/robot/cost.js PORT
// Joins, waits for both trash trucks' robots, rides a camera 6 m off the first one's cab (both
// trucks in view where they can be), and times the page's own render (`__play.frameCost`, N renders
// with the GPU finished) with the robots drawn and hidden by turns, ROUNDS rounds; the draw calls
// and triangles each way (`__play.render`).
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port] = process.argv;
const N = Number(process.env.N || 120), ROUNDS = Number(process.env.ROUNDS || 4);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  // (a name, as every page needs one to join now, D-157's second addition)
  await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); } catch (e) { /* none kept */ } document.cookie = `gm-name=${n}; path=/; max-age=86400; SameSite=Lax`; }, 'film');
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); });
  await page.waitForFunction(() => window.__play.robots().filter((r) => r.here && r.rec && r.rec.kind === 0).length >= 2, null, { timeout: 120000 });
  const aim = () => page.evaluate(() => {
    const rs = window.__play.robots().filter((r) => r.here && r.rec && r.rec.kind === 0);
    const a = rs[0].at, b = rs[1].at, mid = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2];
    const d = Math.hypot(a[0] - b[0], a[2] - b[2]);
    window.__play.cam([a[0] + 6, a[1] + 1.5, a[2] + 6, d < 40 ? mid[0] : a[0], a[1], d < 40 ? mid[2] : a[2]]);
    return +d.toFixed(1);
  });
  const out = { shown: [], hidden: [] };
  let apart = 0;
  for (let k = 0; k < ROUNDS; k++) {
    for (const on of [true, false]) {
      apart = await aim();
      await page.evaluate((v) => window.__play.robotsShow(v), on);
      await sleep(400);
      const ms = await page.evaluate((n) => window.__play.frameCost(n), N);
      const r = await page.evaluate(() => window.__play.render());
      const upd = await page.evaluate((n) => window.__play.robotsTime(n), N);
      out[on ? 'shown' : 'hidden'].push({ ms: +(+ms).toFixed(3), update_ms: +(+upd).toFixed(4), calls: r.calls, tris: r.triangles });
    }
  }
  console.log(JSON.stringify({ apart_m: apart, n: N, ...out, errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
