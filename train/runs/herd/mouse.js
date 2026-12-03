// D-211's first addition's film: the herd by the mouse alone, no command mode. Two pages join a server
// of this build run with PLAY_HERD_DEMO=x,z,secs,smart (`mouse.sh`): 'driver' first (at the wheel of a
// sedan in the street's east lane), then 'film', the caster (14 m south of ten city zombies, the first
// `smart` of them smart). The caster picks the herd on 6 and left-clicks the zombies (a smart one that
// shakes it off shakes its head, its outline flashing red) until all are taken; right-clicks two of
// them; left-clicks a spot on the ground to the west: those two run there (held, berserk); holds the
// right button and drags a box over the rest (the view held still); left-clicks the car: they run at
// it. Filmed in the caster's eye (OUTDIR/f*.png), then from a camera over the kerb, until the driver is
// bitten (and 3 s on) or SECS s.
//   node train/runs/herd/mouse.js PORT OUTDIR X Z
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, xs, zs] = process.argv;
const X = Number(xs), Z = Number(zs);
const SECS = Number(process.env.SECS || 40);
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
  let seat = null;
  for (let i = 0; i < 120 && seat === null; i++) { await sleep(500); seat = await D(() => { const m = window.__play.me(); return m && m.mode === 1 ? m.veh : null; }); }
  if (seat === null) throw new Error('the driver never sat in the sedan');
  await sleep(2500);
  const me = await P(() => window.__play.me().feet);
  const herdAt = [X - 6, me[1], Z];
  let n = 0;
  const t0 = Date.now();
  const log = [];
  const say = (s) => { const l = `${((Date.now() - t0) / 1000).toFixed(1)} s: ${s}`; log.push(l); console.log(l); };
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const snap = async () => {
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    n++;
  };
  const film = async (ms) => { const end = Date.now() + ms; while (Date.now() < end) { await frames(); await snap(); } };
  const still = async (name) => { await frames(); await page.screenshot({ path: path.join(out, `${name}.png`) }); say(`still ${name}`); };
  const ev0 = await P(() => Object.assign({}, window.__play.ev()));
  const evs = async () => { const e = await P(() => window.__play.ev()); const d = {}; for (const k of ['herd_cast', 'herd_shake', 'herd_order', 'pane', 'tear', 'bite', 'spell_fizzle']) d[k] = (e[k] || 0) - (ev0[k] || 0); return d; };
  const left = async () => { await P(() => window.__play.wandLeft(true)); await P(() => window.__play.wandLeft(false)); };
  // 6, the herd; the crosshair on the zombies; left clicks until all ten are taken
  await key('Digit6');
  await P(() => window.__play.spellSet(5));
  await P((a) => window.__play.lookAt(a), herdAt);
  await film(1200);
  let shookSeen = 0;
  for (let i = 0; i < 14; i++) {
    const free = (await P((a) => window.__play.zombiesNear(a, 12), herdAt)).filter((z) => z.held === null);
    if (!free.length) break;
    await P((a) => window.__play.lookAt(a), i === 0 ? herdAt : free[0].at);
    await film(300);
    const s0 = (await evs()).herd_shake;
    await left();
    await film(1100);
    const s1 = (await evs()).herd_shake;
    if (s1 > s0) { shookSeen += s1 - s0; if (shookSeen === s1 - s0) await still('shake'); }
    say(`cast ${i + 1}: ${free.length} were free, ${s1 - s0} shook it off`);
  }
  await still('cast');
  const held = await P(() => window.__play.herds());
  say(`held ${held.mine.length} of ${held.held.length}`);
  // right-click two of them, one after the other
  const mine = (await P((a) => window.__play.zombiesNear(a, 14), herdAt)).filter((z) => held.mine.includes(z.z));
  mine.sort((a, b) => a.at[0] - b.at[0]);
  const two = [mine[0], mine[1]];
  for (const z of two) {
    await P((a) => window.__play.lookAt(a), z.at);
    await film(500);
    await P(() => window.__play.wandRight(true));
    const sel = await P(() => window.__play.wandRight(false));
    await film(500);
    say(`right click on zombie ${z.z}: selected ${JSON.stringify(sel.herdSel)}`);
  }
  await still('two-selected');
  // a left click on the ground 9 m west of the herd: the two run there
  const spot = [herdAt[0] - 9, me[1], herdAt[2] + 3];
  await P((a) => window.__play.lookAt(a), spot);
  await film(400);
  await left();
  say(`left click on the ground at ${spot.map((v) => v.toFixed(1))}: the two sent`);
  await film(5000);
  await still('two-sent');
  // the right held and dragged over the rest: a box, the view held still
  await P(() => window.__play.wandRight(true));
  await P(() => window.__play.wandRight(false)); // (a right click on nothing first: the selection cleared)
  const rest = (await P((a) => window.__play.zombiesNear(a, 14), herdAt)).filter((z) => held.mine.includes(z.z) && !two.some((t) => t.z === z.z));
  // (the crosshair turned to the box's top left corner round the rest as the screen shows them)
  const proj = async () => { const out = []; for (const z of rest) { const a = await P((x) => window.__play.herdAt(x), z.z); if (a) out.push(await P((q) => window.__play.herdProject(q), [a[0], a[1] + 0.3, a[2]])); } return out; };
  const mid = [0, 1, 2].map((k) => rest.reduce((a, z) => a + z.at[k], 0) / rest.length);
  await P((a) => window.__play.lookAt(a), mid);
  await film(300);
  let pv = await proj();
  await P(([x, y]) => window.__play.lookScreen(x, y), [Math.min(...pv.map((q) => q[0])) - 0.08, Math.max(...pv.map((q) => q[1])) + 0.15]);
  await film(500);
  const view0 = await P(() => window.__play.view());
  pv = await proj();
  const fp = [Math.max(...pv.map((q) => q[0])) + 0.08, Math.min(...pv.map((q) => q[1])) - 0.15];
  const W = 1280, H = 720, dx = fp[0] * W / 2, dy = -fp[1] * H / 2;
  await P(() => window.__play.wandRight(true));
  let drag = null;
  // (the mouse moved through the game's own handler while the right is held: the box grows, the
  // view must not turn)
  for (let i = 1; i <= 16; i++) { await P(([a, b]) => window.__play.wandMouse(a, b), [dx / 16, dy / 16]); await frames(); await snap(); }
  drag = await P(() => window.__play.wandDrag(0, 0));
  const view1 = await P(() => window.__play.view());
  await still('box');
  const boxSel = await P(() => window.__play.wandRight(false));
  await film(600);
  await still('box-selected');
  say(`right drag (${drag && drag.drag}, corner ${drag && drag.cur.map((v) => v.toFixed(2))}): selected ${boxSel.herdSel.length} ${JSON.stringify(boxSel.herdSel)} of the ${rest.length} left; the view ${view0.map((v) => v.toFixed(3))} → ${view1.map((v) => v.toFixed(3))}`);
  // a left click on the car's flank: they run at it
  const car = await P((s) => { const v = window.__play.vehicles()[s]; return v ? window.__play.objAt(v.chassis) : null; }, seat);
  await P((a) => window.__play.lookAt(a), [car[0], car[1] + 0.4, car[2]]);
  await film(400);
  await left();
  await film(800);
  const after = await P(() => window.__play.herds());
  say(`left click on the car: orders ${JSON.stringify(after.held.filter((h) => h[1] === held.held.find((x) => held.mine.includes(x[0]))[1]).map((h) => h[2]))}`);
  // the camera over the kerb behind the caster, looking across the street at the car
  await P((c) => window.__play.cam(c), [X - 1, me[1] + 6.5, Z + 11, X, me[1] + 0.3, Z - 1]);
  let bitten = null;
  const end = Date.now() + SECS * 1000;
  while (Date.now() < end) {
    await frames(); await snap();
    const e = await evs();
    const t = (Date.now() - t0) / 1000;
    const hurt = await D(() => window.__play.hurt());
    if (bitten === null && (e.bite > 0 || hurt)) { bitten = t; say('the driver bitten'); }
    if (bitten !== null && t > bitten + 3) break;
  }
  await still('end');
  const summary = { shook: shookSeen, events: await evs(), frames: n, errs: page.errs, derrs: driver.errs, view0, view1, boxSel: boxSel.herdSel.length, rest: rest.length, two: two.map((z) => z.z) };
  console.log(JSON.stringify(summary));
  fs.writeFileSync(path.join(out, 'log.txt'), log.join('\n') + '\n' + JSON.stringify(summary) + '\n');
  await browser.close();
})().catch((e) => { console.error('FAILED', e.stack || e.message); process.exit(1); });
