// D-95's tools filmed from the real page: a headless Chromium on the GPU joins a play server
// started for it (127.0.0.1, `PLAY_START`), takes the sword or the gravity wand, and uses it as a
// player does (the mouse's own events); a second page, where asked, watches from beside. Each
// frame is a PNG in the out dir; `<mode>-frames.json` lists them with when they were taken.
//
//     node tools.js throw <port> <out dir>     the sword thrown (2, right click) and back
//     node tools.js pulse <port> <out dir>     a tap of the gravity wand at a zombie
//     node tools.js shock <port> <out dir>     the gravity wand held on a zombie
//     node tools.js grab <port> <out dir>      held on the top of a truck's side, looking up
//     node tools.js erase <port> <out dir>     the eraser charged 5 s, let go; then held 10 s
//
// The servers it was run with are in each mode's note (`PLAY_ZOMBIE_AT`, `PLAY_TIPPED`); since D-169
// a joiner holds no wand, so start them with `PLAY_WAND=1`.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');

const [,, what, port, outDir] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));
fs.mkdirSync(outDir, { recursive: true });
const ARGS = ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'];

async function open(browser) {
  const page = await browser.newPage({ viewport: { width: 800, height: 450 } });
  page.on('pageerror', (e) => console.log('page error:', e.message));
  await page.addInitScript(() => {
    const W = window.WebSocket;
    window.__got = [];
    window.WebSocket = function (u, p) {
      const ws = new W(u, p);
      ws.addEventListener('message', (ev) => {
        if (typeof ev.data !== 'string') return;
        try { const m = JSON.parse(ev.data); if (m.ev) for (const e of m.ev) window.__got.push({ t: performance.now(), e }); } catch (err) { /* not ours */ }
      });
      return ws;
    };
    window.WebSocket.prototype = W.prototype;
    for (const k of ['CONNECTING', 'OPEN', 'CLOSING', 'CLOSED']) window.WebSocket[k] = W[k];
    Object.defineProperty(document, 'pointerLockElement', { get: () => document.getElementById('view') });
  });
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.snaps() > 10 && window.__play.me() && window.__play.baked, null, { timeout: 180000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; for (const el of document.querySelectorAll('.dev')) el.hidden = true; window.__play.startAudio(); });
  return page;
}

const down = (page, b) => page.evaluate((b) => document.dispatchEvent(new MouseEvent('mousedown', { button: b })), b);
const up = (page, b) => page.evaluate((b) => document.dispatchEvent(new MouseEvent('mouseup', { button: b })), b);
// the look from your eye to a point: yaw and pitch, as the page has them
const lookAt = (page, at) => page.evaluate((at) => {
  const me = window.__play.me(), dx = at[0] - me.feet[0], dy = at[1] - me.feet[1] - 1.62, dz = at[2] - me.feet[2];
  window.__play.setYaw(Math.atan2(-dx, -dz)); window.__play.look(Math.atan2(dy, Math.hypot(dx, dz)));
}, at);
// the nearest zombie's chest: its parts round the nearest part, their middle across the
// ground, 0.4 m under the highest
const zombie = (page) => page.evaluate(() => {
  const me = window.__play.me(), people = window.__play.players();
  // (not a player's body's parts, yours or another's)
  const ps = window.__play.zombiePartsList().filter((p) => people.every((q) => Math.hypot(p.x - q.feet[0], p.z - q.feet[2]) > 1.5));
  if (!ps.length) return null;
  let best = null;
  for (const p of ps) { const d = Math.hypot(p.x - me.feet[0], p.z - me.feet[2]); if (!best || d < best.d) best = { d, p }; }
  const near = ps.filter((p) => Math.hypot(p.x - best.p.x, p.z - best.p.z) < 1.2);
  const x = near.reduce((a, p) => a + p.x, 0) / near.length, z = near.reduce((a, p) => a + p.z, 0) / near.length;
  return [x, Math.max(...near.map((p) => p.y)) - 0.4, z];
});

(async () => {
  const browser = await chromium.launch({ args: ARGS });
  const page = await open(browser);
  let side = null, sideBrowser = null;
  const frames = [];
  const t0 = Date.now();
  const shot = async (name, also) => {
    const file = path.join(outDir, `${what}-${name}.png`);
    await page.screenshot({ path: file });
    const row = { file, t: (Date.now() - t0) / 1000 };
    if (also && side) { row.side = path.join(outDir, `${what}-${name}-side.png`); await side.screenshot({ path: row.side }); }
    frames.push(row);
  };
  // a second page beside, looking at you (PLAY_START's second place)
  const beside = async () => {
    sideBrowser = await chromium.launch({ args: ARGS });
    side = await open(sideBrowser);
    const [a, b] = [await page.evaluate(() => window.__play.me().feet), await side.evaluate(() => window.__play.me().feet)];
    await side.evaluate(([dx, dz]) => { window.__play.slot(1); window.__play.setYaw(Math.atan2(-dx, -dz)); window.__play.look(-0.05); }, [a[0] - b[0], a[2] - b[2]]);
  };

  if (what === 'throw') {
    // PLAY_START="0,200;-9,197": you at (0, 200) looking along -z; the second page's camera up
    // and behind you to the left. Thrown twice: filmed from your eye, then from above beside
    // (one page's pictures at a time, so they come quickly)
    await beside();
    // (its camera lifted 7 m over the ground behind and left of you, looking down the flight:
    // the spinning blade is level, edge on from a standing eye)
    await side.evaluate(() => window.__play.cam([-8, 7, 204, -1.5, 1.2, 192]));
    await page.evaluate(() => { window.__play.slot(2); window.__play.setYaw(0); window.__play.look(0); });
    await sleep(1500);
    for (const who of ['eye', 'side']) {
      const cam = who === 'eye' ? page : side;
      const t = Date.now();
      await page.evaluate(() => window.__play.throw());
      for (let i = 0; i < 16 && Date.now() - t < 3000; i++) {
        const file = path.join(outDir, `throw-${who}-${String(i).padStart(2, '0')}.png`);
        await cam.screenshot({ path: file });
        frames.push({ file, t: (Date.now() - t) / 1000 });
      }
      await sleep(1500);
    }
    const evs = await page.evaluate(() => window.__got.filter((g) => g.e.k.startsWith('sword_')).map((g) => g.e.k));
    console.log('THROW events', evs, 'away now', await page.evaluate(() => window.__play.swordAway()));
  }
  if (what === 'pulse' || what === 'shock') {
    // PLAY_START="-15,10;-21,16" PLAY_ZOMBIE_AT=-15,17,2: a zombie 7 m before you
    if (what === 'shock') await beside();
    await page.evaluate(() => window.__play.slot(3));
    // (where the zombie PLAY_ZOMBIE_AT=-15,22 puts walks to in 2.5 s, at its chest; `zombie()`
    // where the page's parts say, if it finds one nearer)
    await sleep(2500);
    const z = (what === 'pulse' ? null : await zombie(page)) || [-15, 1.15, 19.5];
    await lookAt(page, z);
    await sleep(300);
    await shot('00', true);
    if (what === 'pulse') {
      await page.evaluate(() => { document.dispatchEvent(new MouseEvent('mousedown', { button: 0 })); document.dispatchEvent(new MouseEvent('mouseup', { button: 0 })); });
      for (let i = 1; i <= 10; i++) { await sleep(110); await shot(String(i).padStart(2, '0')); }
    } else {
      await down(page, 0);
      for (let i = 1; i <= 12; i++) { await sleep(160); await shot(String(i).padStart(2, '0'), true); }
      await up(page, 0);
      for (let i = 13; i <= 15; i++) { await sleep(300); await shot(String(i).padStart(2, '0'), true); }
    }
    const evs = await page.evaluate(() => window.__got.map((g) => g.e.k).filter((k) => ['pulse', 'pulse_hit', 'shock', 'smoke', 'fried', 'shock_off'].includes(k)));
    console.log(what.toUpperCase(), 'events', JSON.stringify(evs));
  }
  if (what === 'grab') {
    // PLAY_TIPPED=dually:90 PLAY_START="-15,15": the dually on its side at (-15, 24), you 9 m
    // off its underside; aimed at the highest point of it the page draws, held, looking up
    await page.evaluate(() => window.__play.slot(3));
    await sleep(2500);
    const top = await page.evaluate(() => {
      const me = window.__play.me(), yaw = Math.atan2(-(-15 - me.feet[0]), -(24 - me.feet[2]));
      window.__play.setYaw(yaw);
      for (let p = 0.6; p > -0.2; p -= 0.005) {
        const h = window.__play.hitAt(yaw, p, 20);
        if (h && Math.hypot(h[0] + 15, h[2] - 24) < 3.5 && h[1] > 0.4) return [yaw, p - 0.01, h];
      }
      return null;
    });
    console.log('GRAB aimed at', JSON.stringify(top));
    await page.evaluate(([y, p]) => { window.__play.setYaw(y); window.__play.look(p); }, top);
    await sleep(300);
    await shot('00');
    await down(page, 0);
    for (let i = 1; i <= 16; i++) {
      await sleep(160);
      if (i > 3) await page.evaluate(() => { const v = window.__play.view(); window.__play.look(v[1] + 0.05); });
      await shot(String(i).padStart(2, '0'));
    }
    const w = await page.evaluate(() => window.__play.wands());
    console.log('GRAB the wands section', JSON.stringify(w));
    await up(page, 0);
    await sleep(1500);
    await shot('17');
  }
  if (what === 'erase') {
    // PLAY_START="-15,10" PLAY_ZOMBIE_AT=-14,21,7 PLAY_TIPPED=sedan:0: a zombie set down 11 m
    // before you as it charges, a sedan 14 m; the eraser charged 5.3 s and let go along +z;
    // then held 13 s
    await page.evaluate(() => { window.__play.slot(3); window.__play.setYaw(Math.PI); window.__play.look(-0.08); });
    await sleep(3000);
    await shot('00');
    await down(page, 2);
    // (at 1, 2.5, 4 and 5.1 s held)
    for (const [i, wait] of [[1, 1000], [2, 1500], [3, 1500], [4, 1100]]) { await sleep(wait); await shot(String(i).padStart(2, '0')); }
    await sleep(200);
    await up(page, 2);
    for (let i = 5; i <= 16; i++) { await sleep(280); await shot(String(i).padStart(2, '0')); }
    const evs = await page.evaluate(() => window.__got.map((g) => g.e.k).filter((k) => k.startsWith('erase') || k === 'fizzle'));
    console.log('ERASE events', JSON.stringify(evs));
    await sleep(800);
    // held 10 s: it goes off in your hand (held 13 s by the clock: the server's seconds run
    // behind it on a loaded machine)
    await down(page, 2);
    await sleep(8000);
    for (let i = 17; i <= 26; i++) { await sleep(500); await shot(String(i).padStart(2, '0')); }
    await up(page, 2);
    const evs2 = await page.evaluate(() => window.__got.map((g) => g.e.k).filter((k) => k.startsWith('erase') || k === 'erased'));
    console.log('ERASE then', JSON.stringify(evs2), 'mode', await page.evaluate(() => window.__play.me().mode));
  }
  if (what === 'skull') {
    // PLAY_START="-15,10;-15,15": the grab held on another player 5 m before you; your page's
    // camera brought close to them (your look, which the grab follows, unchanged), filming the
    // current's skeleton flash and its skull
    await beside();
    await page.evaluate(() => window.__play.slot(3));
    await sleep(800);
    const them = await page.evaluate(() => { const me = window.__play.you(); return window.__play.players().find((q) => q.id !== me).feet; });
    await lookAt(page, [them[0], them[1] + 1.2, them[2]]);
    await sleep(300);
    await down(page, 0);
    await sleep(400);
    await page.evaluate((a) => window.__play.cam([a[0] + 1.1, a[1] + 1.75, a[2] + 1.2, a[0], a[1] + 1.35, a[2]]), them);
    const t = Date.now();
    for (let i = 0; Date.now() - t < 7500 && i < 50; i++) {
      const file = path.join(outDir, `skull-${String(i).padStart(2, '0')}.png`);
      await page.screenshot({ path: file });
      frames.push({ file, t: (Date.now() - t) / 1000 });
    }
    await up(page, 0);
    const evs = await page.evaluate(() => window.__got.map((g) => g.e.k).filter((k) => ['wand_grab', 'shock', 'fried', 'shock_off', 'gun_steal'].includes(k)));
    console.log('SKULL events', JSON.stringify(evs));
  }
  if (what === 'held') {
    // PLAY_START="-15,10": each wand held, in three colours (the one given, an orange, black):
    // the sword at rest and lit, the gravity wand at rest, on a crate, charging the eraser 3 s,
    // the connector and the contraption (D-95's addition)
    for (const colour of ['#47c8ff', '#ff7a47', '#000000']) {
      await page.evaluate((c) => { const el = document.getElementById('colour'); el.value = c; el.dispatchEvent(new Event('input')); }, colour);
      await page.evaluate(() => { window.__play.setYaw(Math.PI); window.__play.look(-0.12); });
      const tag = colour.slice(1);
      await page.evaluate(() => window.__play.slot(2)); await sleep(1200); await shot(`${tag}-sword`);
      await page.evaluate(() => window.__play.grab(true)); await sleep(900); await shot(`${tag}-sword-lit`);
      await page.evaluate(() => window.__play.grab(false)); await sleep(500);
      await page.evaluate(() => window.__play.slot(3)); await sleep(1200); await shot(`${tag}-grav`);
      await page.evaluate(() => window.__play.aimCrate()); await sleep(300);
      await down(page, 0); await sleep(1300); await shot(`${tag}-grav-held`); await up(page, 0); await sleep(600);
      await page.evaluate(() => { window.__play.setYaw(Math.PI); window.__play.look(-0.12); });
      await down(page, 2); await sleep(3000); await shot(`${tag}-grav-charge`); await up(page, 0); await up(page, 2); await sleep(800);
      await page.evaluate(() => window.__play.slot(4)); await sleep(900); await shot(`${tag}-wand4`);
      await page.evaluate(() => window.__play.slot(5)); await sleep(900); await shot(`${tag}-wand5`);
    }
  }
  fs.writeFileSync(path.join(outDir, `${what}-frames.json`), JSON.stringify(frames));
  console.log(`${what}: ${frames.length} frames`);
  if (sideBrowser) await sideBrowser.close();
  await browser.close();
})();
