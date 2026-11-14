// D-153's addition: every drivable vehicle's dash drawn from its seat, each put in at the end of
// the world's vehicles as one just built at the factory is.
//   node train/runs/sightlines/dashall.js PORT MODELS
// The server runs with PLAY_SEAT_DEMO=x,z,heading,secs,models ('+' between them). For each model
// as it comes: the page's dash list (`__play.dash()`) has the vehicle you sit in, its cluster's
// face within 2 m of your eyes (the helicopter's from its seat, not its chase view) and lit.
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, models] = process.argv;
const want = models.split(',');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 640, height: 360 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (_) { /* none */ } });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; });
  const now = () => page.evaluate(() => {
    const P = window.__play, me = P.me();
    if (!me || me.mode !== 1) return null;
    const v = P.vehicles()[me.veh];
    if (!v) return null;
    const cam = P.camPos(), d = P.dash().find((q) => q.veh === me.veh);
    return { model: v.model, n: P.vehicles().length, dash: d ? { lit: d.lit, far: Math.hypot(d.at[0] - cam[0], d.at[1] - cam[1], d.at[2] - cam[2]) } : null, drawn: P.dash().length };
  });
  const seen = {};
  const t0 = Date.now();
  while (Object.keys(seen).length < want.length && Date.now() - t0 < 1800000) {
    const a = await now();
    if (!a || seen[a.model] || !want.includes(a.model)) { await sleep(300); continue; }
    await page.evaluate(() => { window.__play.lookIn(0, 0); if (window.__play.heliView) window.__play.heliView(0); });
    await sleep(2500);
    const b = await now();
    if (!b || b.model !== a.model) continue;
    seen[b.model] = b;
    console.error(b.model, JSON.stringify(b));
  }
  const bad = want.filter((m) => !seen[m] || !seen[m].dash || seen[m].dash.far > 2 || !seen[m].dash.lit);
  console.log(JSON.stringify({ checked: Object.keys(seen).length, bad, missing: want.filter((m) => !seen[m]), errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
