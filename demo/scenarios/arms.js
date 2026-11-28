// Arms that hold what you carry (D-104), from the real page: two headless Chromium pages on the
// GPU join a play server started for them (127.0.0.1, `PLAY_START="a;b"` face to face,
// `PLAY_GUNS=pistol,rifle,shotgun`, and since D-169 `PLAY_WAND=1`: a joiner holds no wand), each in
// its own browser (a second tab is held back).
//
//     node arms.js cost <port> <out dir> <label>
//         alpha looks at bravo 3.5 m off while both hold each item in turn (the guns, the sword,
//         the gravity wand; hands without PLAY_GUNS), bravo nodding its look up and down: on
//         alpha's page the frame's own time (median, 90th) over 4 s, the draw calls, and the
//         snapshots' bytes as they came. Runs against any build, before arms or after.
//
//     node arms.js pics <port> <out dir>
//         first person: each item from the hip and down the sights; strips of the shotgun's
//         pump and loading, the pistol's and the rifle's magazine change, the bolt, the sword's
//         swing and twirl and its throw. Third person, from bravo: alpha holding each item,
//         level, looking up and looking down, down the sights; alpha's pump, reload and swing.
//
//     node arms.js hit <port> <out dir>
//         bravo fires the pistol at points on alpha's drawn forearms (alpha holding the rifle down
//         the sights), aimed on bravo's page at the drawn mesh; the zone the server says it struck.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');

const [,, what, port, outDir, label] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));
fs.mkdirSync(outDir, { recursive: true });
const ARGS = ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'];
const W = Number(process.env.VIEW_W || 1280), H = Number(process.env.VIEW_H || 720);

async function open(browser, name) {
  const page = await browser.newPage({ viewport: { width: W, height: H } });
  page.on('pageerror', (e) => console.log(`page ${name} error:`, e.message));
  await page.addInitScript(() => {
    const Ws = window.WebSocket;
    window.__got = []; window.__bin = [];
    window.WebSocket = function (u, p) {
      const ws = new Ws(u, p);
      ws.addEventListener('message', (ev) => {
        if (typeof ev.data !== 'string') { window.__bin.push([performance.now(), ev.data.byteLength]); if (window.__bin.length > 4000) window.__bin.splice(0, 1000); return; }
        try { const m = JSON.parse(ev.data); if (m.ev) for (const e of m.ev) window.__got.push({ t: performance.now(), e }); } catch (err) { /* not ours */ }
      });
      return ws;
    };
    window.WebSocket.prototype = Ws.prototype;
    for (const k of ['CONNECTING', 'OPEN', 'CLOSING', 'CLOSED']) window.WebSocket[k] = Ws[k];
    Object.defineProperty(document, 'pointerLockElement', { get: () => document.getElementById('view') });
  });
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.snaps() > 10 && window.__play.me() && window.__play.baked, null, { timeout: 180000 });
  await page.evaluate((n) => {
    document.getElementById('lock').hidden = true;
    for (const el of document.querySelectorAll('.dev')) el.hidden = true;
    const nm = document.getElementById('name'); nm.value = n; nm.dispatchEvent(new Event('change'));
  }, name);
  if (process.env.MOON) await page.evaluate((t) => window.__play.moon(t), Number(process.env.MOON));
  return page;
}

const median = (a) => { const b = [...a].sort((x, y) => x - y); return b.length ? b[Math.floor(b.length / 2)] : NaN; };
const p90 = (a) => { const b = [...a].sort((x, y) => x - y); return b.length ? b[Math.floor(b.length * 0.9)] : NaN; };
const down = (page, b) => page.evaluate((b) => document.dispatchEvent(new MouseEvent('mousedown', { button: b })), b);
const up = (page, b) => page.evaluate((b) => document.dispatchEvent(new MouseEvent('mouseup', { button: b })), b);
// face the other page's player: yaw and pitch from your eye to their chest (or `dy` over it)
const face = (pg, other, dy = 0) => pg.evaluate(([o, dy]) => {
  const me = window.__play.me();
  const dx = o[0] - me.feet[0], dz = o[2] - me.feet[2];
  window.__play.setYaw(Math.atan2(-dx, -dz)); window.__play.look(Math.atan2(o[1] + 1.35 + dy - me.feet[1] - 1.62, Math.hypot(dx, dz)));
}, [other, dy]);
const feet = (pg) => pg.evaluate(() => window.__play.me().feet);

// hold an item: a gun by name (1 again until it is in hand), 'sword', 'grav', 'hands'
async function hold(pg, item) {
  if (item === 'sword') { await pg.evaluate(() => window.__play.slot(2)); return true; }
  if (item === 'grav') { await pg.evaluate(() => window.__play.slot(3)); return true; }
  await pg.evaluate(() => window.__play.slot(1));
  await sleep(300);
  if (item === 'hands') return (await pg.evaluate(() => window.__carried().length)) === 0;
  for (let i = 0; i < 4; i++) {
    if ((await pg.evaluate(() => window.__carried()[0])) === item) return true;
    await pg.evaluate(() => window.__play.swap());
    await sleep(900);
  }
  return (await pg.evaluate(() => window.__carried()[0])) === item;
}

(async () => {
  const bA = await chromium.launch({ args: ARGS });
  const alpha = await open(bA, 'alpha');
  const bB = await chromium.launch({ args: ARGS });
  const bravo = await open(bB, 'bravo');
  const renderer = await alpha.evaluate(() => { const c = document.createElement('canvas').getContext('webgl2'); const d = c && c.getExtension('WEBGL_debug_renderer_info'); return d ? c.getParameter(d.UNMASKED_RENDERER_WEBGL) : 'unknown'; });
  console.log(`renderer ${renderer}`);
  const carried = await alpha.evaluate(() => window.__carried().slice());
  const items = (process.env.ITEMS ? process.env.ITEMS.split(',') : [...carried, 'sword', 'grav', ...(carried.length ? [] : ['hands'])]);
  const faceUp = async () => { const [a, b] = [await feet(alpha), await feet(bravo)]; await face(alpha, b); await face(bravo, a); return [a, b]; };

  if (what === 'cost') {
    // bravo nods: its pitch ±0.5 rad at half a cycle a second, while alpha's page is measured
    let nodding = false;
    for (const item of items) {
      const okA = await hold(alpha, item), okB = await hold(bravo, item);
      if (!okA || !okB) { console.log(`COST ${label} ${item}: not held (alpha ${okA}, bravo ${okB})`); continue; }
      await faceUp();
      await sleep(1500);
      nodding = true;
      const nodding2 = (async () => { const t0 = Date.now(); while (nodding) { await bravo.evaluate((t) => window.__play.look(0.5 * Math.sin(Math.PI * t)), (Date.now() - t0) / 1000); await sleep(50); } })();
      await alpha.evaluate(() => { window.__frameMs.length = 0; window.__bin.length = 0; if (window.__armsMs) window.__armsMs.length = 0; });
      const calls = [];
      const t0 = Date.now();
      while (Date.now() - t0 < 4000) { calls.push((await alpha.evaluate(() => window.__play.render())).calls); await sleep(200); }
      const [ms, bin, arms] = await alpha.evaluate(() => [window.__frameMs.slice(), window.__bin.slice(), window.__armsMs ? window.__armsMs.slice() : []]);
      nodding = false; await nodding2;
      const span = bin.length > 1 ? (bin[bin.length - 1][0] - bin[0][0]) / 1000 : 1;
      const bytes = bin.reduce((s, b) => s + b[1], 0);
      console.log(`COST ${label} ${item}: the frame's own time ${median(ms).toFixed(2)} ms median, ${p90(ms).toFixed(2)} at the 90th, over ${ms.length} frames; draw calls ${Math.min(...calls)} to ${Math.max(...calls)} (median ${median(calls)}); snapshots ${bin.length}, ${(bytes / Math.max(1, bin.length)).toFixed(1)} bytes each on average, ${(bytes / span).toFixed(0)} bytes a second${arms.length ? `; the arms' own time ${(median(arms) * 1000).toFixed(0)} µs median, ${(p90(arms) * 1000).toFixed(0)} at the 90th` : ''}`);
      // (and posing the arms and placing the others' things, timed over many: this build's only)
      const each = await alpha.evaluate(() => (window.__armsCost ? [1, 2, 3].map(() => window.__armsCost(3000)) : null));
      if (each) console.log(`COST ${label} ${item}: your arms ${each.map((e) => e.own).join(', ')} µs a frame, the others' held things ${each.map((e) => e.others).join(', ')} µs (${each[0].held} drawn), three timings of 3,000`);
      await alpha.screenshot({ path: path.join(outDir, `cost-${label}-${item}-alpha.png`) });
    }
  }

  // bravo's camera placed `d` m from alpha's chest, `side` rad round from alpha's front, looking at
  // alpha's chest (a viewer's camera: no hands or tool in it)
  const yawOf = (pg) => pg.evaluate(() => window.__play.view()[0]);
  const camAt = async (d, side = 0.35, h = 1.45) => {
    const a = await feet(alpha), y = await yawOf(alpha) + side;
    await bravo.evaluate(([a, y, d, h]) => window.__play.cam([a[0] - Math.sin(y) * d, a[1] + h, a[2] - Math.cos(y) * d, a[0], a[1] + 1.25, a[2]]), [a, y, d, h]);
  };
  const shot = (pg, name) => pg.screenshot({ path: path.join(outDir, `${name}.png`) });

  if (what === 'fp') {
    // first person (alpha), looking along the street
    for (const item of items) {
      if (!(await hold(alpha, item))) { console.log(`FP ${item}: not held`); continue; }
      await alpha.evaluate(() => { window.__play.setYaw(Math.PI / 2); window.__play.look(-0.05); window.__play.aim(false); });
      await sleep(1400);
      await shot(alpha, `fp-${item}`);
      console.log(`FP ${item}: ${JSON.stringify(await alpha.evaluate(() => window.__arms()))}; ${(await alpha.evaluate(() => window.__play.render())).calls} draw calls`);
      if (carried.includes(item)) {
        await alpha.evaluate(() => window.__play.aim(true)); await sleep(1300);
        await shot(alpha, `fp-${item}-sights`);
        await alpha.evaluate(() => window.__play.aim(false)); await sleep(500);
      }
      if (item === 'sword') {
        await alpha.evaluate(() => window.__play.grab(true)); await sleep(900); await shot(alpha, 'fp-sword-lit');
        await alpha.evaluate(() => { window.__swingHold = null; window.__play.grab(false); }); await sleep(600);
      }
      if (item === 'grav') {
        // (the grab at the sky: nothing in reach, the hands as they are while it works)
        await alpha.evaluate(() => window.__play.look(0.5)); await sleep(300);
        await down(alpha, 0); await sleep(1200); await shot(alpha, 'fp-grav-grab'); await up(alpha, 0); await sleep(600);
        await alpha.evaluate(() => window.__play.look(-0.05));
      }
      if (item === 'hands') {
        // a crate held in the hands, if one is near
        const d = await alpha.evaluate(() => window.__play.aimCrate());
        if (d && d < 3) { await down(alpha, 0); await sleep(1200); await shot(alpha, 'fp-hands-holding'); await up(alpha, 0); await sleep(600); }
      }
    }
    // the strips: q held through each working
    const strip = async (gun, which, qs) => {
      if (!(await hold(alpha, gun))) return;
      await alpha.evaluate(() => { window.__play.setYaw(Math.PI / 2); window.__play.look(-0.05); window.__play.aim(false); });
      await sleep(1200);
      if (which === 'pump' || which === 'bolt') await alpha.evaluate(() => window.__gunAnim({ feeds: true }));
      if (which === 'load') await alpha.evaluate(() => window.__gunAnim({ loadMag: window.__play.gunState ? window.__play.gunState().mag : 0 }));
      for (const q of qs) {
        await alpha.evaluate(([w, q]) => { if (w === 'load') window.__loadQ = q; else if (w === 'reload') window.__reloadQ = q; else window.__animQ = q; }, [which, q]);
        await sleep(which === 'load' && q === qs[0] ? 900 : 350);
        await shot(alpha, `strip-${which}-${gun}-${q}`);
      }
      await alpha.evaluate(() => { window.__animQ = null; window.__loadQ = null; window.__reloadQ = null; window.__gunAnim({ feeds: false, loadMag: -1 }); });
      await sleep(500);
    };
    if (carried.includes('shotgun')) { await strip('shotgun', 'pump', [0, 0.15, 0.3, 0.38, 0.5, 0.7, 0.85, 1.0]); await strip('shotgun', 'load', [0.1, 0.3, 0.5, 0.7, 0.85, 0.99]); }
    if (carried.includes('pistol')) await strip('pistol', 'reload', [0.05, 0.2, 0.35, 0.5, 0.65, 0.8, 0.95]);
    if (carried.includes('rifle')) { await strip('rifle', 'reload', [0.05, 0.2, 0.35, 0.5, 0.65, 0.8, 0.95]); await strip('rifle', 'bolt', [0, 0.15, 0.3, 0.45, 0.6, 0.75, 0.9]); }
    // the sword's swing: its path held round a circle, then the twirl's; then thrown
    if (await hold(alpha, 'sword')) {
      await alpha.evaluate(() => { window.__play.setYaw(Math.PI / 2); window.__play.look(-0.05); window.__play.grab(true); });
      await sleep(900);
      for (const [r, name] of [[0.5, 'swing'], [1.1, 'twirl']]) {
        for (let i = 0; i < 8; i++) {
          const a = (i / 8) * Math.PI * 2;
          await alpha.evaluate((s) => { window.__swingHold = s; }, [r * Math.cos(a), r * Math.sin(a)]);
          await sleep(250); await shot(alpha, `strip-${name}-${i}`);
        }
      }
      await alpha.evaluate(() => { window.__swingHold = null; window.__play.grab(false); });
      await sleep(600);
      await alpha.evaluate(() => window.__play.throw());
      for (let i = 0; i < 6; i++) { await sleep(60); await shot(alpha, `strip-throw-${i}`); }
      await sleep(3000);
    }
  }

  if (what === 'tp') {
    // third person: bravo's camera 2.6 m before alpha (a little round to its right), alpha
    // facing it; level, up, down, down the sights, and from the side
    await hold(bravo, 'pistol');
    for (const item of items) {
      if (!(await hold(alpha, item))) continue;
      await faceUp();
      await alpha.evaluate(() => window.__play.aim(false));
      const level = await alpha.evaluate(() => window.__play.view()[1]);
      for (const [n, p] of [['level', 0], ['up', 0.7], ['down', -0.7]]) {
        await alpha.evaluate((p) => window.__play.look(p), level + p);
        await camAt(2.6); await sleep(1100); await shot(bravo, `tp-${item}-${n}`);
      }
      await alpha.evaluate((p) => window.__play.look(p), level);
      if (carried.includes(item)) { await alpha.evaluate(() => window.__play.aim(true)); await sleep(1100); await camAt(2.6); await sleep(200); await shot(bravo, `tp-${item}-sights`); }
      await camAt(2.4, Math.PI / 2, 1.5); await sleep(500); await shot(bravo, `tp-${item}-side`);
      await alpha.evaluate(() => window.__play.aim(false));
      if (item === 'sword') {
        await alpha.evaluate(() => window.__play.grab(true)); await sleep(900); await camAt(2.8); await sleep(200); await shot(bravo, 'tp-sword-lit');
        for (const [n, s] of [['left', [0.9, 0.1]], ['twirl', [1.6, 0.6]]]) { await alpha.evaluate((s) => { window.__swingHold = s; }, s); await sleep(600); await shot(bravo, `tp-sword-swing-${n}`); }
        await alpha.evaluate(() => { window.__swingHold = null; window.__play.grab(false); }); await sleep(600);
      }
      if (item === 'grav') { await alpha.evaluate((p) => window.__play.look(p), level + 0.4); await down(alpha, 0); await sleep(1200); await camAt(2.6); await sleep(200); await shot(bravo, 'tp-grav-grab'); await up(alpha, 0); await sleep(600); }
      await bravo.evaluate(() => window.__play.cam(null));
      // what bravo's page draws: alpha's held thing's grip against alpha's drawn right hand
      console.log(`TP ${item}: ${JSON.stringify(await bravo.evaluate(() => window.__held()))}`);
    }
    // the workings, a frame every 100 ms
    const film = async (gun, start, n, name) => {
      if (!(await hold(alpha, gun))) return;
      await faceUp(); await alpha.evaluate(() => window.__play.aim(false)); await sleep(900);
      await camAt(1.9, 0.6);
      await start();
      const offs = [];
      for (let i = 0; i < n; i++) { await sleep(100); await shot(bravo, `tp-${name}-${i}`); offs.push(...(await bravo.evaluate(() => window.__held())).map((h) => h.off)); }
      console.log(`TP ${name}: grip off the drawn hand (m) ${offs.map((o) => o == null ? '-' : o.toFixed(3)).join(' ')}`);
      await bravo.evaluate(() => window.__play.cam(null));
      await sleep(1500);
    };
    // (a shot into the sky, not at bravo; then the look back on bravo for the working)
    const fireOnce = async () => {
      const p0 = await alpha.evaluate(() => window.__play.view()[1]);
      await alpha.evaluate(() => window.__play.look(1.3)); await sleep(250);
      await alpha.evaluate(() => { document.dispatchEvent(new MouseEvent('mousedown', { button: 0 })); document.dispatchEvent(new MouseEvent('mouseup', { button: 0 })); });
      await sleep(250); await alpha.evaluate((p) => window.__play.look(p), p0); await sleep(250);
    };
    if (carried.includes('shotgun')) await film('shotgun', async () => { await fireOnce(); await sleep(300); await alpha.evaluate(() => window.__play.reload()); }, 7, 'pump');
    if (carried.includes('pistol')) await film('pistol', async () => { await fireOnce(); await sleep(300); await alpha.evaluate(() => window.__play.reload(2000)); }, 15, 'reload');
    if (carried.includes('rifle')) await film('rifle', async () => { await fireOnce(); await sleep(300); await alpha.evaluate(() => window.__play.reload()); }, 8, 'bolt');
    if (carried.includes('shotgun')) await film('shotgun', async () => { await alpha.evaluate(() => window.__play.reload(1500)); }, 8, 'load');
    if (await hold(alpha, 'sword')) {
      await faceUp(); await alpha.evaluate(() => window.__play.grab(true)); await sleep(900); await camAt(2.8);
      for (let i = 0; i < 8; i++) { const a = (i / 8) * Math.PI * 2; await alpha.evaluate((s) => { window.__swingHold = s; }, [1.1 * Math.cos(a), 1.1 * Math.sin(a)]); await sleep(300); await shot(bravo, `tp-swing-${i}`); }
      await alpha.evaluate(() => { window.__swingHold = null; window.__play.grab(false); }); await sleep(600);
      await alpha.evaluate(() => window.__play.throw());
      for (let i = 0; i < 5; i++) { await sleep(70); await shot(bravo, `tp-throw-${i}`); }
      await bravo.evaluate(() => window.__play.cam(null));
    }
  }


  if (what === 'seat') {
    // PLAY_TIPPED=sedan:0 sets a sedan down at (-15, 24) facing +z; PLAY_START="-13,24;-17,24"
    // puts alpha by its driver's door and bravo by the passenger's. Alpha gets in (E) and steers
    // left a little, bravo rides shotgun (E); bravo's camera on alpha from beside the driver's
    // door and from before the car, alpha's on bravo from beside the passenger's door
    await sleep(1500);
    await alpha.evaluate(() => window.__play.press('KeyE')); await sleep(2000);
    await bravo.evaluate(() => window.__play.press('KeyE')); await sleep(2500);
    console.log(`SEAT alpha mode ${await alpha.evaluate(() => window.__play.mode())}, bravo mode ${await bravo.evaluate(() => window.__play.mode())}`);
    const car = await bravo.evaluate(() => { const v = window.__play.vehicles().findIndex((v) => v.model === 'sedan' && v.chassis != null && window.__play.pose(v.chassis) && Math.hypot(window.__play.pose(v.chassis)[0] + 15, window.__play.pose(v.chassis)[2] - 24) < 3); return v < 0 ? null : window.__play.pose(window.__play.vehicles()[v].chassis); });
    if (!car) { console.log('SEAT no sedan at (-15, 24)'); } else {
      const at = (p, x, y, z) => { const [qx, qy, qz, qw] = p.slice(3), c = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]; const v = [x, y, z], u = [qx, qy, qz], t = c(u, v).map((k) => 2 * k), w = c(u, t); return [0, 1, 2].map((i) => p[i] + v[i] + qw * t[i] + w[i]); };
      const look = (pg, from, to) => pg.evaluate(([f, t]) => window.__play.cam([...f, ...t]), [from, to]);
      await look(bravo, at(car, 2.3, 0.75, 0.1), at(car, 0.38, 0.45, 0.15)); await sleep(800); await shot(bravo, 'seat-driver-door');
      await look(bravo, at(car, 0.2, 1.1, 3.0), at(car, 0, 0.4, 0.1)); await sleep(800); await shot(bravo, 'seat-front');
      await look(bravo, at(car, 0.38, 2.4, 0.2), at(car, 0.38, 0.4, 0.2)); await sleep(800); await shot(bravo, 'seat-above');
      await look(alpha, at(car, -2.3, 0.75, 0.1), at(car, -0.38, 0.45, 0.15)); await sleep(800); await shot(alpha, 'seat-passenger-door');
      // (with D-96's engines: E inside starts it, and a running engine rumbles what it drives)
      if (process.env.START_ENGINE) { await alpha.evaluate(() => window.__play.press('KeyE')); await sleep(2000); console.log(`SEAT engines ${JSON.stringify(await alpha.evaluate(() => window.__play.engines ? window.__play.engines() : null))}`); await look(bravo, at(car, 2.3, 0.75, 0.1), at(car, 0.38, 0.45, 0.15)); await sleep(600); await shot(bravo, 'seat-driver-door-running'); }
      // the wheel turned: A held a second
      await alpha.evaluate(() => { window.__play.cam(null); window.__play.keys.add('KeyA'); }); await sleep(1200);
      await look(bravo, at(car, 0.2, 1.1, 3.0), at(car, 0, 0.4, 0.1)); await sleep(600); await shot(bravo, 'seat-front-steer');
      await alpha.evaluate(() => window.__play.keys.delete('KeyA'));
      await bravo.evaluate(() => window.__play.cam(null)); await alpha.evaluate(() => window.__play.cam(null));
    }
  }

  if (what === 'pov') {
    // D-106: alpha looks along the street at the wall (yaw pi/2); bravo's camera behind alpha's
    // right shoulder, looking past alpha the way alpha looks. Each thing: alpha's own view, then
    // bravo's; the rifle from the hip and down the scope (its laser); then a tap of the gravity
    // wand: where the server set the pulse off against the tip each page draws, and the pulse's
    // first drawn place on each page
    const behind = async () => {
      const a = await feet(alpha), y = await yawOf(alpha);
      const f = [-Math.sin(y), 0, -Math.cos(y)], r = [Math.cos(y), 0, -Math.sin(y)];
      await bravo.evaluate(([a, f, r]) => window.__play.cam([a[0] + r[0] * 1.7 - f[0] * 0.6, a[1] + 1.7, a[2] + r[2] * 1.7 - f[2] * 0.6, a[0] + f[0] * 2.2, a[1] + 1.35, a[2] + f[2] * 2.2]), [a, f, r]);
    };
    const look = async (p = -0.04) => { await alpha.evaluate((p) => { window.__play.setYaw(Math.PI / 2); window.__play.look(p); }, p); };
    for (const item of items) {
      if (!(await hold(alpha, item))) continue;
      await alpha.evaluate(() => window.__play.aim(false)); await look(); await sleep(1300);
      await shot(alpha, `pov-${item}`); await behind(); await sleep(500); await shot(bravo, `pov-${item}-seen`);
      console.log(`POV ${item}: your hands ${JSON.stringify(await alpha.evaluate(() => (window.__arms ? window.__arms() : null)))}; as bravo draws them ${JSON.stringify(await bravo.evaluate(() => (window.__held ? window.__held().map((h) => h.off) : null)))}`);
      if (item === 'rifle') {
        // (down the scope at the wall, clear of the car)
        await alpha.evaluate(() => { window.__play.setYaw(Math.PI / 2 - 0.22); window.__play.aim(true); }); await sleep(1500);
        await shot(alpha, 'pov-rifle-scope'); await behind(); await sleep(500); await shot(bravo, 'pov-rifle-scope-seen');
        console.log(`POV rifle laser: ${JSON.stringify(await bravo.evaluate(() => (window.__laser ? window.__laser() : null)))}`);
        await alpha.evaluate(() => window.__play.aim(false)); await sleep(400);
      }
      await bravo.evaluate(() => window.__play.cam(null));
    }
    if (await hold(alpha, 'grav')) {
      await look(-0.08); await sleep(1200); await behind(); await sleep(300);
      const aId = await alpha.evaluate(() => window.__play.you());
      for (let n = 0; n < Number(process.env.TAPS || 3); n++) {
        // (each page's drawn tip of alpha's wand: alpha's own (the page's hook, or worked out from
        // master's rest pose for the gravity wand and the camera), bravo's from the held wand's
        // place and grip; the pulses' first drawn places, where the page has the hook)
        const tipA = async () => alpha.evaluate(() => {
          if (window.__tipNow) return window.__tipNow();
          const c = window.__play.camPos(), [y, p] = window.__play.view();
          const q = new THREE.Quaternion().setFromEuler(new THREE.Euler(p, y, 0, 'YXZ'));
          const w = new THREE.Quaternion().setFromEuler(new THREE.Euler(0.08, 0.06, 0, 'YXZ'));
          return new THREE.Vector3(0, 0, -0.27).applyQuaternion(w).add(new THREE.Vector3(0.19, -0.13, -0.45)).applyQuaternion(q).add(new THREE.Vector3(...c)).toArray();
        });
        const tipB = async () => bravo.evaluate((who) => {
          const h = (window.__held() || []).find((x) => x.id === who);
          if (!h) return null;
          const a = new THREE.Vector3(...h.at), g = new THREE.Vector3(...h.grip);
          return a.clone().add(g.sub(a).normalize().multiplyScalar(0.27)).toArray();
        }, aId);
        for (const pg of [alpha, bravo]) await pg.evaluate(() => { if (window.__pulsesWatch) window.__pulsesWatch(true); });
        const tipAt = await tipA(), bravoTip = await tipB();
        const t0 = await alpha.evaluate(() => { document.dispatchEvent(new MouseEvent('mousedown', { button: 0 })); setTimeout(() => document.dispatchEvent(new MouseEvent('mouseup', { button: 0 })), 60); return performance.now(); });
        await sleep(90); await shot(alpha, `pov-pulse-${n}-a`); await shot(bravo, `pov-pulse-${n}-b`);
        await sleep(700);
        const ev = await alpha.evaluate((t0) => window.__got.filter((g) => g.t > t0 && g.e.k === 'pulse').map((g) => g.e), t0);
        const seenA = await alpha.evaluate(() => (window.__pulsesWatch ? window.__pulsesWatch(false) : []));
        const seenB = await bravo.evaluate(() => (window.__pulsesWatch ? window.__pulsesWatch(false) : []));
        const d = (a, b) => (a && b ? Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]).toFixed(3) : '-');
        const e = ev[0];
        console.log(`POV pulse ${n}: set off at ${e ? e.at.map((v) => v.toFixed(3)).join(', ') : '-'}; alpha's drawn tip ${tipAt.map((v) => v.toFixed(3)).join(', ')} (${d(e && e.at, tipAt)} m off), bravo's drawn tip of alpha's wand ${d(e && e.at, bravoTip)} m off; first drawn on alpha's page ${seenA[0] ? d(seenA[0].at, seenA[0].tip) : '-'} m from its tip then, on bravo's ${seenB[0] ? d(seenB[0].at, seenB[0].tip) : '-'} m`);
        await sleep(600);
      }
    }
    await bravo.evaluate(() => window.__play.cam(null));
  }

  if (what === 'barrel') {
    // D-106's addition (the owner: "the line of sight on the shotgun w/o right click, it isn't
    // pointing at the actual target, it needs to be shifted more to the right i guess"): alpha holds
    // each gun from the hip, its look on the nearest lamp post down the street at the eye's height
    // (the post in the middle of the view); how far the barrel's line from the muzzle points off the
    // eye's line to the post, and to the points on that line 5, 10 and 20 m out (the page's
    // `__barrels`), in alpha's own view and as bravo, beside alpha, draws alpha's gun; a picture of
    // each. BARREL_MOST=deg: the most allowed at 10 m, where the barrels meet the eye's line, and
    // 1° more at the post (alpha's own; bravo's 0.7° more again, the record's pitch a byte). Then
    // alpha fires the shotgun down the street: how far the gun in alpha's hands is thrown on
    // bravo's page, and how far alpha goes back.
    const most = Number(process.env.BARREL_MOST || 0);
    const me = await alpha.evaluate(() => window.__play.me().id);
    const target = await alpha.evaluate(() => {
      const f = window.__play.me().feet, ps = window.__play.props().filter((q) => q.kind === 'post');
      const ahead = ps.map((q) => ({ q, dx: q.at[0] - f[0], dz: q.at[2] - f[2] })).filter((o) => o.dx < -4 && Math.abs(o.dz) < Math.abs(o.dx) * 0.4);
      ahead.sort((a, b) => Math.hypot(a.dx, a.dz) - Math.hypot(b.dx, b.dz));
      return ahead.length ? ahead[0].q.at : null;
    });
    console.log(`BARREL target: the lamp post at ${target ? target.map((v) => v.toFixed(1)).join(', ') : 'none (looking down the street)'}`);
    const rows = [];
    let bad = false;
    for (const gun of carried) {
      if (!(await hold(alpha, gun))) continue;
      await alpha.evaluate((t) => {
        window.__play.aim(false);
        const m = window.__play.me().feet;
        if (!t) { window.__play.setYaw(Math.PI / 2); window.__play.look(0); return; }
        const dx = t[0] - m[0], dz = t[2] - m[2];
        window.__play.setYaw(Math.atan2(-dx, -dz)); window.__play.look(0);
      }, target);
      await sleep(1800);
      const w = await alpha.evaluate(() => window.__barrels());
      const e = w.eye, a = w.aim, d = Math.hypot(a[0] - e[0], a[1] - e[1], a[2] - e[2]);
      const along = (D) => [0, 1, 2].map((k) => e[k] + (a[k] - e[k]) / d * D);
      const row = { gun, dist: w.dist, mine: {}, theirs: {} };
      for (const [label, A] of [['5 m', along(5)], ['10 m', along(10)], ['20 m', along(20)], ['the post', a]]) {
        const m = await alpha.evaluate((A) => window.__barrels(A), A);
        const b = await bravo.evaluate((A) => window.__barrels(A), A);
        const o = b.others.find((x) => x.id === me);
        row.mine[label] = m.mine ? m.mine.deg : null;
        row.theirs[label] = o ? o.deg : null;
      }
      rows.push(row);
      await shot(alpha, `barrel-${gun}`);
      const f = (r) => Object.entries(r).map(([k, v]) => `${k} ${v == null ? '-' : v.toFixed(2) + '°'}`).join(', ');
      console.log(`BARREL ${gun} from the hip (the post ${row.dist} m off): your own view ${f(row.mine)}; drawn on the other page ${f(row.theirs)}`);
      if (most) for (const [k, m] of [['10 m', most], ['the post', most + 1]]) {
        if (row.mine[k] == null || row.mine[k] > m || row.theirs[k] == null || row.theirs[k] > m + 0.7) bad = true;
      }
    }
    console.log(most ? `BARREL-MOST ${most}°: ${bad ? 'FAIL' : 'ok, every gun within it'}` : 'BARREL-MOST none set');
    if (bad) process.exitCode = 1;
    // the shotgun's kick in alpha's hands, as bravo sees it
    if (carried.includes('shotgun') && (await hold(alpha, 'shotgun'))) {
      const [a] = [await feet(alpha)];
      await face(bravo, a, -0.3);
      await alpha.evaluate(() => { window.__play.setYaw(Math.PI / 2); window.__play.look(0); window.__play.aim(false); });
      await sleep(1500);
      const start = await feet(alpha);
      // (the gun in alpha's hands on bravo's page against alpha's feet, at rest and as it kicks)
      const drawn = () => bravo.evaluate((id) => { const h = window.__held().find((x) => x.id === id); const f = window.__play.players().find((q) => q.id === id); return h && f ? [h.at[0] - f.feet[0], h.at[1] - f.feet[1], h.at[2] - f.feet[2]] : null; }, me);
      const rest = await drawn();
      await alpha.evaluate(() => { document.dispatchEvent(new MouseEvent('mousedown', { button: 0 })); document.dispatchEvent(new MouseEvent('mouseup', { button: 0 })); });
      let most = 0;
      const t0 = Date.now();
      while (Date.now() - t0 < 450) { const d = await drawn(); if (d && rest) most = Math.max(most, Math.hypot(d[0] - rest[0], d[1] - rest[1], d[2] - rest[2])); await sleep(10); }
      console.log(`KICK alpha's shotgun on bravo's page: thrown at most ${most.toFixed(3)} m from where it rests against alpha's feet`);
      await sleep(1200);
      const end = await feet(alpha);
      console.log(`KICK alpha's shotgun from the hip: moved ${Math.hypot(end[0] - start[0], end[2] - start[2]).toFixed(2)} m back`);
    }
  }

  if (what === 'seen') {
    // D-106's addition (the owner: "make sure ammo is visible on the gun scenarios, can make parts
    // of the arm translucent if needed"): for each gun, from the hip, down the sights (not the
    // rifle: its scope), and through each working held at points along it (from the hip, then
    // with the sights held), how much of the rounds drawn on it your view shows (the page's
    // `__roundsSeen`: red pixels of them with your arms drawn, against with them hidden); a
    // picture of each. FLOOR=x: the least share allowed.
    const floor = Number(process.env.FLOOR || 0);
    const rows = [];
    const measure = async (label) => {
      await sleep(250);
      const m = await alpha.evaluate(() => window.__roundsSeen());
      rows.push({ label, ...m });
      return m;
    };
    const look = () => alpha.evaluate(() => { window.__play.setYaw(Math.PI / 2); window.__play.look(-0.05); });
    const workings = {
      pistol: [['reload', [0.1, 0.3, 0.5, 0.7, 0.9]]],
      rifle: [['reload', [0.1, 0.3, 0.5, 0.7, 0.9]], ['bolt', [0.15, 0.3, 0.45, 0.6, 0.75, 0.9]]],
      shotgun: [['pump', [0.15, 0.3, 0.45, 0.6, 0.75, 0.9]], ['load', [0.1, 0.3, 0.5, 0.7, 0.9]]],
    };
    for (const gun of carried) {
      if (!(await hold(alpha, gun))) continue;
      await alpha.evaluate(() => window.__play.aim(false)); await look(); await sleep(1300);
      await measure(`${gun} hip`); await shot(alpha, `seen-${gun}-hip`);
      if (gun !== 'rifle') {
        await alpha.evaluate(() => window.__play.aim(true)); await sleep(1300);
        await measure(`${gun} sights`); await shot(alpha, `seen-${gun}-sights`);
        await alpha.evaluate(() => window.__play.aim(false)); await sleep(800);
      }
      // (each working from the hip, then with the sights held: the rifle's eye leaves its scope)
      for (const [which, qs] of workings[gun] || []) for (const sights of [false, true]) {
        const tag = sights ? `${which} sights` : which;
        await alpha.evaluate((s) => window.__play.aim(s), sights);
        if (which === 'pump' || which === 'bolt') await alpha.evaluate(() => window.__gunAnim({ feeds: true }));
        if (which === 'load') await alpha.evaluate(() => window.__gunAnim({ loadMag: window.__play.gunState().mag }));
        for (const q of qs) {
          await alpha.evaluate(([w, q]) => { if (w === 'load') window.__loadQ = q; else if (w === 'reload') window.__reloadQ = q; else window.__animQ = q; }, [which, q]);
          await sleep(q === qs[0] ? 900 : 200);
          await measure(`${gun} ${tag} ${q}`);
          if (q === qs[Math.floor(qs.length / 2)]) await shot(alpha, `seen-${gun}-${tag.replace(' ', '-')}`);
        }
        await alpha.evaluate(() => { window.__animQ = null; window.__loadQ = null; window.__reloadQ = null; window.__gunAnim({ feeds: false, loadMag: -1 }); window.__play.aim(false); });
        await sleep(800);
      }
    }
    for (const r of rows) console.log(`SEEN ${r.label}: ${r.withArms} of ${r.without} round pixels (${r.share == null ? '-' : (100 * r.share).toFixed(1) + '%'}), arms drawn ${r.arms}`);
    // each situation's least share
    // (a situation whose rounds are never in the view at all counts as none of them seen)
    const worst = {}, seenAny = {};
    for (const r of rows) { const k = r.label.replace(/ [0-9.]+$/, ''); worst[k] = Math.min(worst[k] ?? 1, r.share ?? 1); if (!(k in seenAny)) seenAny[k] = false; if (r.share != null) seenAny[k] = true; }
    for (const k in worst) if (!seenAny[k]) worst[k] = 0;
    for (const [k, v] of Object.entries(worst)) console.log(`SEEN-LEAST ${k}: ${(100 * v).toFixed(1)}%`);
    const low = Object.entries(worst).filter(([, v]) => v < floor);
    console.log(floor ? `SEEN-FLOOR ${(100 * floor).toFixed(0)}%: ${low.length ? 'FAIL ' + low.map(([k]) => k).join(', ') : 'ok, every situation over it'}` : 'SEEN-FLOOR none set');
    if (low.length) process.exitCode = 1;
  }

  if (what === 'hit') {
    // alpha holds the rifle down the sights, facing bravo; bravo aims at points on alpha's drawn
    // forearms as its page draws them, and fires the pistol at each
    await hold(alpha, process.env.HIT_ITEM || 'rifle');
    await hold(bravo, 'pistol');
    const [a, b] = await faceUp();
    await alpha.evaluate((s) => window.__play.aim(s), process.env.HIT_SIGHTS !== '0');
    await bravo.evaluate(() => window.__play.aim(true));
    await sleep(2000);
    const n = Number(process.env.HIT_SHOTS || 6);
    const rows = [];
    for (let i = 0; i < n; i++) {
      // a point on the drawn forearm (left, right in turn), its face nearest the eye and facing it
      if ((await alpha.evaluate(() => window.__play.me().mode)) !== 0) { console.log('HIT alpha is down'); break; }
      const pt = await bravo.evaluate((i) => window.__armPoint(i), i);
      if (!pt) { console.log('HIT no drawn forearm'); break; }
      await bravo.evaluate((p) => { const c = window.__play.camPos(); const dx = p[0] - c[0], dy = p[1] - c[1], dz = p[2] - c[2]; window.__play.setYaw(Math.atan2(-dx, -dz)); window.__play.look(Math.atan2(dy, Math.hypot(dx, dz))); }, pt.at);
      await sleep(300);
      const t = await bravo.evaluate(() => { document.dispatchEvent(new MouseEvent('mousedown', { button: 0 })); document.dispatchEvent(new MouseEvent('mouseup', { button: 0 })); return performance.now(); });
      await sleep(450);
      const struck = await bravo.evaluate(([t, you]) => window.__got.filter((g) => g.t > t && g.e.k === 'strike' && g.e.player != null).map((g) => g.e.zone), [t, await alpha.evaluate(() => window.__play.you())]);
      rows.push({ part: pt.part, struck: struck[0] || 'nothing' });
      console.log(`HIT ${i}: aimed at the drawn ${pt.part} (${pt.at.map((v) => v.toFixed(3)).join(', ')}), the server: ${struck[0] || 'nothing'}`);
    }
    const arm = rows.filter((r) => r.struck === 'arm').length;
    console.log(`HIT ${arm} of ${rows.length} aimed at a drawn forearm struck the arm; ${JSON.stringify(rows.map((r) => r.struck))}`);
  }
  await bA.close(); await bB.close();
})();
