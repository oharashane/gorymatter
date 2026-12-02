// D-211's film: a herd sent across a street onto a car with a player in it. Two pages join a server of
// this build run with PLAY_HERD_DEMO=x,z (`scenes.sh`): 'driver' first (the scene puts them at the wheel
// of a sedan in the street's east lane), then 'film', the caster (set down on the west side, 10 m from
// ten city zombies that face away). The caster picks the herd on 6 and casts on the zombies; holds F
// (command mode), drags a box round them, puts the cursor on the car and clicks; lets F go. Filmed in
// the caster's eye while commanding (OUTDIR/f*.png) and from a camera over the west kerb after, until
// the driver is bitten (and 4 s on) or SECS s.
//   node train/runs/herd/film.js PORT OUTDIR X Z
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, xs, zs] = process.argv;
const X = Number(xs), Z = Number(zs);
const SECS = Number(process.env.SECS || 70);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const open = async (name, w, h) => {
    const page = await browser.newPage({ viewport: { width: w, height: h } });
    await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); localStorage.setItem('gm-colour', n === 'film' ? '#ff4fd8' : '#38f2ff'); } catch (e) {} }, name);
    page.errs = [];
    page.on('pageerror', (e) => page.errs.push(e.message));
    await page.goto(`http://127.0.0.1:${port}/`);
    await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
    await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
    return page;
  };
  const driver = await open('driver', 480, 270);
  const page = await open('film', 1280, 720);
  const P = (f, a) => page.evaluate(f, a);
  const D = (f, a) => driver.evaluate(f, a);
  const frames = () => P(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  const key = (code) => P((c) => { window.dispatchEvent(new KeyboardEvent('keydown', { code: c })); window.dispatchEvent(new KeyboardEvent('keyup', { code: c })); }, code);
  // (the scene: the driver at the wheel, the caster set down)
  let seat = null;
  for (let i = 0; i < 120 && !seat; i++) { await sleep(500); seat = await D(() => { const m = window.__play.me(); return m && m.mode === 1 ? m.veh : null; }); }
  if (seat === null) throw new Error('the driver never sat in the sedan');
  await sleep(2500);
  const car = await P((s) => { const v = window.__play.vehicles()[s]; return v ? window.__play.objAt(v.chassis) : null; }, seat);
  const me = await P(() => window.__play.me().feet);
  const herdAt = [X - 6, me[1], Z];
  console.log(`driver in slot ${seat} at ${car && car.slice(0, 3).map((v) => v.toFixed(1))}; the caster at ${me.map((v) => v.toFixed(1))}`);
  let n = 0;
  const t0 = Date.now();
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const snap = async () => {
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    n++;
  };
  const film = async (ms) => { const end = Date.now() + ms; while (Date.now() < end) { await frames(); await snap(); } };
  const still = async (name) => { await frames(); await page.screenshot({ path: path.join(out, `${name}.png`) }); console.log('still', name, ((Date.now() - t0) / 1000).toFixed(1)); };
  const ev0 = await P(() => Object.assign({}, window.__play.ev()));
  const evs = async () => { const e = await P(() => window.__play.ev()); const d = {}; for (const k of ['herd_cast', 'herd_order', 'herd_release', 'pane', 'tear', 'grab', 'bite', 'cut', 'spell_fizzle']) d[k] = (e[k] || 0) - (ev0[k] || 0); return d; };
  // 6, the herd; the look on the zombies; cast
  await key('Digit6');
  await P(() => window.__play.spellSet(5));
  await P((a) => window.__play.lookAt(a), herdAt);
  await film(1500);
  await P(() => window.__play.click());
  await film(900);
  // (again at any not yet taken, as a player would: the look meets the nearest zombie first, and the
  // circle is about where it meets)
  for (let i = 0; i < 10; i++) {
    const left = (await P((a) => window.__play.zombiesNear(a, 12), herdAt)).filter((z) => z.held === null);
    if (!left.length) break;
    await P((a) => window.__play.lookAt(a), left[0].at);
    await film(400);
    await P(() => window.__play.click());
    await film(700);
  }
  await still('cast');
  const held = await P(() => window.__play.herds());
  console.log(`held: ${held.mine.length} mine of ${held.held.length}`);
  // F held: the cursor; a box dragged round them; the cursor onto the car; click
  await P(() => window.__play.herdCommand(true));
  await film(500);
  const around = { c: await P((a) => window.__play.herdProject(a), herdAt) };
  const a = [around.c[0] - 0.32, around.c[1] + 0.3], b = [around.c[0] + 0.32, around.c[1] - 0.25];
  for (let i = 0; i <= 8; i++) { const k = i / 8; await P(([x, y]) => window.__play.herdCursor(x, y), [k * a[0], k * a[1]]); await frames(); await snap(); }
  await P(() => window.__play.herdDown());
  for (let i = 1; i <= 14; i++) { const k = i / 14; await P(([x, y]) => window.__play.herdCursor(x, y), [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]); await frames(); await snap(); }
  await still('box');
  const sel = await P(() => window.__play.herdUp(false));
  await film(700);
  await still('selected');
  const carNow = await P((s) => { const v = window.__play.vehicles()[s]; return v ? window.__play.objAt(v.chassis) : null; }, seat);
  // (at the car's flank)
  const cc = await P((p) => window.__play.herdProject([p[0], p[1] + 0.4, p[2]]), carNow);
  const cur = await P(() => window.__play.herds());
  for (let i = 1; i <= 12; i++) { const k = i / 12; await P(([x, y]) => window.__play.herdCursor(x, y), [b[0] + (cc[0] - b[0]) * k, b[1] + (cc[1] - b[1]) * k]); await frames(); await snap(); }
  await still('on-car');
  // (a click that took a zombie of yours selects it, one past the car sends them there: tried
  // again a little along the car until the selection is sent at it)
  const offs = [[0, 0], [0.02, 0.01], [-0.02, 0.01], [0.04, 0], [-0.04, 0], [0, 0.03]];
  for (const [dx, dy] of offs) {
    await P(([x, y]) => window.__play.herdCursor(x, y), [cc[0] + dx, cc[1] + dy]);
    await P(() => window.__play.herdDown());
    await P(() => window.__play.herdUp(false));
    await film(500);
    const h = await P(() => window.__play.herds());
    if (h.held.some((x) => x[2] === 'attack')) break;
  }
  await film(400);
  await P(() => window.__play.herdCommand(false));
  console.log(`selected ${sel.length}; ${cur.outlines} outlines; events ${JSON.stringify(await evs())}`);
  // the camera over the west kerb, behind the caster, looking across the street at the car
  const cam = [X - 1, me[1] + 6.5, Z + 11, X, me[1] + 0.3, Z - 1];
  await P((c) => window.__play.cam(c), cam);
  let bitten = null, broke = null;
  const end = Date.now() + SECS * 1000;
  let half = false;
  while (Date.now() < end) {
    await frames(); await snap();
    const e = await evs();
    const t = (Date.now() - t0) / 1000;
    if (!half && Date.now() > end - SECS * 1000 + 8000) { await still('crossing'); half = true; }
    if (broke === null && e.tear > 0) { broke = t; await still('broke'); }
    const hurt = await D(() => window.__play.hurt());
    if (bitten === null && (e.bite > 0 || hurt)) { bitten = t; }
    if (bitten !== null && t > bitten + 4) break;
  }
  if (bitten !== null) await still('bitten');
  // (a close one at the car)
  await P((c) => window.__play.cam(c), [carNow[0] - 4.5, carNow[1] + 3.2, carNow[2] + 5, carNow[0], carNow[1] + 0.6, carNow[2]]);
  await film(2500);
  await still('at-car');
  console.log(JSON.stringify({ broke, bitten, events: await evs(), frames: n, errs: page.errs, derrs: driver.errs, herds: await P(() => window.__play.herds()) }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
