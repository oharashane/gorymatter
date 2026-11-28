// Rights a tipped truck as a player does (D-62), through the real game page: a headless
// Chromium joins a play server started with PLAY_TIPPED (the truck set down tipped) and
// PLAY_START (you some metres off it) and PLAY_WAND=1 (D-169: a joiner holds no wand), walks up to
// it, takes out the gravity wand (3), aims
// where a player would, presses and holds the left button, raises the view with the mouse,
// and reads back from the snapshots how the truck turns.
//
//     node righting.js <port> <out dir> <model> <aim> <rate> [reel] [button]
//         aim: top (just under its outline's top as you see it), middle, low
//         rate: how fast the view goes up, rad/s (the mouse, for 1.5 s; less than 0, down)
//         reel: wheel notches sent after the press (+ out, - in), one every 0.2 s
//         button: rigid (the right button, the wand's rigid beam, D-79) or rope (the left)
//
// Prints one JSON line: what the press held (the chassis or another piece), the truck's up
// (1 upright, 0 on its side, -1 on its roof) over time, whether the hold let go, and a picture.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');

const [,, port, outDir, model, aim, rateS, reelS, buttonS] = process.argv;
const button = buttonS === 'rope' ? 0 : 2;
const rate = Number(rateS || 1), reelN = Number(reelS || 0);
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));
fs.mkdirSync(outDir, { recursive: true });

(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 960, height: 540 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.addInitScript(() => {
    Object.defineProperty(document, 'pointerLockElement', { get: () => document.getElementById('view') });
  });
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.snaps() > 10 && window.__play.me(), null, { timeout: 120000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.6); });
  await sleep(2500);
  const truck = async () => page.evaluate((model) => {
    const v = window.__play.vehicles().find((x) => x.model === model);
    if (!v) return null;
    const p = window.__play.pose(v.chassis);
    if (!p || !p.length) return null;
    const [x, y, z, qx, qy, qz, qw] = p;
    // its up: (0, 1, 0) turned by its rotation
    const up = [2 * (qx * qy - qw * qz), 1 - 2 * (qx * qx + qz * qz), 2 * (qy * qz + qw * qx)];
    return { id: v.chassis, at: [x, y, z], up };
  }, model);
  const t0 = await truck();
  if (!t0) { console.log(JSON.stringify({ error: `no ${model}` })); await browser.close(); return; }
  // walk up to it, to 5 m off its middle
  await page.evaluate(() => window.__play.slot(3));
  for (let i = 0; i < 200; i++) {
    const me = await page.evaluate(() => window.__play.me());
    const dx = t0.at[0] - me.feet[0], dz = t0.at[2] - me.feet[2];
    if (Math.hypot(dx, dz) < 5) break;
    await page.evaluate(([dx, dz]) => { window.__play.setYaw(Math.atan2(-dx, -dz)); window.__play.keys.add('KeyW'); }, [dx, dz]);
    await sleep(50);
  }
  await page.evaluate(() => window.__play.keys.delete('KeyW'));
  await sleep(600);
  // aim: face it, and find in the page's own picture where its outline is, by casting from the
  // camera at pitches up and down from its middle
  const aimed = await page.evaluate(([at, aim]) => {
    const me = window.__play.me();
    const cam = window.__play.camPos();
    const dx = at[0] - cam[0], dy = at[1] - cam[1], dz = at[2] - cam[2];
    const flat = Math.hypot(dx, dz);
    const yaw0 = Math.atan2(-dx, -dz), mid = Math.atan2(dy, flat);
    window.__play.setYaw(yaw0);
    const hitAt = (p) => {
      const h = window.__play.hitAt(yaw0, p, flat + 4);
      return h && h[1] > me.feet[1] + 0.15 ? h : null;
    };
    // its outline as seen: the lowest and highest pitch the look meets it at
    let lo = null, hi = null;
    for (let q = mid - 0.8; q < mid + 0.8; q += 0.005) if (hitAt(q)) { if (lo === null) lo = q; hi = q; }
    let p = mid;
    if (lo !== null) p = aim === 'top' ? hi - 0.02 : aim === 'low' ? lo + 0.02 : (lo + hi) / 2;
    window.__play.look(p);
    return { pitch: +p.toFixed(3), mid: +mid.toFixed(3), at: hitAt(p) };
  }, [t0.at, aim]);
  await sleep(400);
  // press and hold (the rigid beam charges, then locks)
  await page.evaluate((b) => document.dispatchEvent(new MouseEvent('mousedown', { button: b })), button);
  if (button === 2) await sleep(450);
  // (what it holds, once the snapshots say: they come 0.1 s behind)
  let heldId = 0xffff;
  const heldSeen = [];
  for (let i = 0; i < 100 && heldId === 0xffff; i++) { await sleep(50); const m = await page.evaluate(() => { const me = window.__play.me(); return [me.held, me.tool, me.mode, me.id, !!me.line]; }); heldSeen.push(m); heldId = m[0]; if (m[4]) break; }
  if (process.env.RIGHT_DEBUG) console.log('held seen', JSON.stringify(heldSeen), 'chassis', t0.id);
  // (the rope holds by a line, not as held: what its line's end is on)
  const lineOn = await page.evaluate(() => { const me = window.__play.me(); return me.line ? me.line : null; });
  const heldWhat = heldId === t0.id ? 'chassis' : heldId !== 0xffff ? await page.evaluate((id) => window.__play.objInfo(id), heldId) : lineOn ? 'rope' : 'nothing';
  // raise the view with the mouse, as fast as `rate`, for 1.5 s; the wheel as asked
  const k = await page.evaluate(() => 0.0022 * window.__play.guns().fov / 72);
  const pxPerFrame = rate / 60 / k;
  const track = [];
  const tStart = Date.now();
  let let_go = null, reelSent = 0;
  for (let f = 0; f < 60 * 6; f++) {
    if (f < 90) await page.evaluate((m) => document.dispatchEvent(new MouseEvent('mousemove', { movementX: 0, movementY: -m })), pxPerFrame);
    if (reelN && reelSent < Math.abs(reelN) && f % 12 === 0) { await page.evaluate((n) => window.__play.wheel(n), Math.sign(reelN)); reelSent++; }
    await sleep(1000 / 60);
    if (f % 6 === 0) {
      const t = await truck();
      const held = await page.evaluate(() => { const me = window.__play.me(); return me.held !== 0xffff || !!me.line; });
      if (let_go === null && !held) let_go = (Date.now() - tStart) / 1000;
      track.push([+((Date.now() - tStart) / 1000).toFixed(2), +t.up[1].toFixed(3), +t.at[1].toFixed(2)]);
    }
  }
  const pitchEnd = await page.evaluate(() => window.__play.view()[1]);
  await page.screenshot({ path: path.join(outDir, `${model}-${aim}-${rate}.png`) });
  await page.evaluate((b) => document.dispatchEvent(new MouseEvent('mouseup', { button: b })), button);
  await sleep(2500);
  const tEnd = await truck();
  const stood = track.find((r) => r[1] > Math.cos(25 * Math.PI / 180));
  console.log(JSON.stringify({ model, aim, rate, reel: reelN, button: button === 2 ? 'rigid' : 'rope', up0: +t0.up[1].toFixed(3), aimed, held: heldWhat, let_go, stood: stood ? stood[0] : null, upEnd: +tEnd.up[1].toFixed(3), riseMax: +(Math.max(...track.map((r) => r[2])) - t0.at[1]).toFixed(2), pitchEnd: +pitchEnd.toFixed(2), track: track.filter((_, i) => i % 5 === 0), errors }));
  await browser.close();
})();
