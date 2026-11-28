// D-153's addition: every drivable vehicle's dash drawn from its seat, each put in at the end of
// the world's vehicles as one just built at the factory is.
//   node train/runs/sightlines/dashall.js PORT MODELS
// The server runs with PLAY_SEAT_DEMO=x,z,heading,secs,models ('+' between them), and with
// PLAY_NO_LOWRIDER=1 at the usual spot (-9, -34.4): the lowrider's home is there, and a car put in
// there stands inside it, the lowrider's dark dash at your knees. Any other dash within 1.5 m of
// your eyes fails the check. For each model
// as it comes: the page's dash list (`__play.dash()`) has the vehicle you sit in, its cluster's
// face within 2 m of your eyes (the helicopter's from its seat, not its chase view) and lit. A model
// may carry the factory's numbers as the seat demo takes them (`trackcar:electric`,
// `pickup:diesel:tall`): then its cluster is its own (an electric motor's battery, no rev counter;
// a diesel's red line under the model's), and its engine is heard as its power unit is (an electric
// motor's whine, a diesel's note), D-153's additions.
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, models] = process.argv;
const entries = models.split(','), want = entries.map((e) => e.split(':')[0]);
const specOf = Object.fromEntries(entries.map((e) => [e.split(':')[0], e.split(':').slice(1)]));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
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
    const far = (q) => Math.hypot(q.at[0] - cam[0], q.at[1] - cam[1], q.at[2] - cam[2]);
    // (any other vehicle's dash at your eyes: a second face in your view)
    const others = P.dash().filter((q) => q.veh !== me.veh && far(q) < 1.5).map((q) => `${q.model} ${far(q).toFixed(2)} m`);
    return { model: v.model, n: P.vehicles().length, sent: v.dash || null, others, engine: P.engine ? P.engine(me.veh) : null, dash: d ? { lit: d.lit, far: Math.hypot(d.at[0] - cam[0], d.at[1] - cam[1], d.at[2] - cam[2]), face: d.face, ev: d.ev, red: d.red, top: d.top, cell: d.cell } : null, drawn: P.dash().length };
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
  const spec = (m) => {
    const [power] = specOf[m] || [], d = seen[m].dash;
    // (and its engine heard as its power unit is: an electric motor's whine, a diesel's note)
    const e = seen[m].engine || {};
    if (power === 'electric') return d.ev && d.cell >= 32 && e.ev;
    if (power === 'diesel') return !d.ev && d.cell >= 32 && !e.ev && e.diesel;
    return true;
  };
  const bad = want.filter((m) => !seen[m] || !seen[m].dash || seen[m].dash.far > 2 || !seen[m].dash.lit || !spec(m) || seen[m].others.length);
  console.log(JSON.stringify({ checked: Object.keys(seen).length, bad, missing: want.filter((m) => !seen[m]), errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
