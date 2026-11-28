// Measures the guns from the real game page (D-65, D-66): a headless Chromium on the GPU joins a
// play server started for it, holds the gun, and fires as a player does (the mouse's own
// events, the page's own kick), reading back where the server says each round went.
//
//     node guns.js aim <port> <out dir> [shots]
//         down the sights, level, at a flat wall straight ahead; before each round the
//         view is put back on the same point, as a player puts the sights back. For each round:
//         where it hit against where the front sight's dot was on the screen at the click, in
//         the wall's plane (cm up, cm right), and the distance.
//
//     node guns.js rounds <port> <out dir>
//         each gun carried, full, after four shots and after seven, from the hip and down the
//         sights: the rounds drawn on it (D-91). `strip <port> <out dir> <pump|load|reload|bolt>
//         <gun>` pictures its working held at points; `frame <port> <out dir> <label>` the frame's
//         own time and draws with each gun in hand.
//
// The server: PLAY_START=x,z (where you start), PLAY_GUNS=pistol (what you hold), PLAY_WAND=1 for the
// sword and the gravity wand (D-169: a joiner holds none), bound to
// 127.0.0.1. `aim` looks along -z (yaw 0), at the warehouse's north wall (its face at z -186) through the
// yard's north gate (x -50 to -32).
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');

const [,, what, port, outDir, nShots] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));
fs.mkdirSync(outDir, { recursive: true });

(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  page.on('pageerror', (e) => console.log('page error:', e.message));
  // the events the server sends, kept with when they came; and the mouse held as if locked
  await page.addInitScript(() => {
    const W = window.WebSocket;
    window.__got = [];
    window.WebSocket = function (u, p) {
      const ws = new W(u, p);
      // (what the page last sent as its input, for the tests)
      const send = ws.send.bind(ws);
      ws.send = (d) => { if (typeof d === 'string' && d.includes('"throws"')) window.__lastSent = d; return send(d); };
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
  await page.waitForFunction(() => window.__play && window.__play.snaps() > 10 && window.__play.me(), null, { timeout: 120000 });
  const renderer = await page.evaluate(() => { const c = document.createElement('canvas').getContext('webgl2'); const d = c && c.getExtension('WEBGL_debug_renderer_info'); return d ? c.getParameter(d.UNMASKED_RENDERER_WEBGL) : 'unknown'; });
  console.log(`renderer ${renderer}`);
  await page.evaluate(() => { document.getElementById('lock').hidden = true; });
  // (MOON=t pins the night's clock there, 0 moonrise: the same light for every picture)
  if (process.env.MOON) await page.evaluate((t) => window.__play.moon(t), Number(process.env.MOON));
  if (what !== 'cost') await page.waitForFunction(() => (window.__play.gun().have || !window.__needGun) && window.__play.baked, null, { timeout: 120000 });

  const mine = async (k, since) => page.evaluate(([k, since]) => {
    const you = window.__play.me().id;
    return window.__got.filter((g) => g.t > since && g.e.k === k && g.e.by === you).map((g) => g.e);
  }, [k, since]);
  const click = async () => page.evaluate(() => {
    document.dispatchEvent(new MouseEvent('mousedown', { button: 0 }));
    document.dispatchEvent(new MouseEvent('mouseup', { button: 0 }));
    return performance.now();
  });

  if (what === 'aim') {
    const n = Number(nShots || 5);
    await page.evaluate(() => { window.__play.setYaw(0); window.__play.look(0); window.__play.aim(true); });
    await sleep(1200);
    const rows = [];
    for (let i = 0; i < n; i++) {
      await page.evaluate(() => { window.__play.setYaw(0); window.__play.look(0); });
      await sleep(700);
      // where the eye is and where the front sight's dot is on the screen, as drawn now
      const at = await page.evaluate(() => {
        const s = window.__play.sight ? window.__play.sight() : null;
        return { cam: window.__play.camPos(), dot: s, laser: window.__laser ? window.__laser().mine : null };
      });
      if (i === 0) await page.screenshot({ path: path.join(outDir, 'sights.png'), clip: { x: 640 - 90, y: 360 - 60, width: 180, height: 120 } });
      const t = await click();
      let shot = null;
      for (let w = 0; w < 40 && !shot; w++) { await sleep(25); shot = (await mine('shot', t))[0]; }
      if (!shot) { console.log(`round ${i + 1}: no shot came back`); continue; }
      // (the shotgun pumped for the next, the rifle's bolt worked, D-70)
      if (shot.kind === 'shotgun' || shot.kind === 'rifle') { await page.evaluate(() => window.__play.reload()); await sleep(1400); }
      // the dot's line: from the eye through the dot as drawn (the page says where it is, or
      // the pistol's sight as it was drawn before D-65: 6 mm under the eye, 0.637 m out)
      const c = at.cam;
      const u = at.dot ? [at.dot[0] - c[0], at.dot[1] - c[1], at.dot[2] - c[2]] : [0, -0.006, -0.637];
      // (the shotgun's: the middle of its pellets)
      const to = shot.tos ? [0, 1, 2].map((i) => shot.tos.reduce((a, q) => a + q[i], 0) / shot.tos.length) : shot.to;
      const k = (to[2] - c[2]) / u[2];
      const p = [c[0] + u[0] * k, c[1] + u[1] * k, c[2] + u[2] * k];
      const up = (to[1] - p[1]) * 100, right = (to[0] - p[0]) * 100;
      const d = c[2] - to[2];
      // (the rifle's laser, D-91 addition: its dot as drawn at the click, against where the round struck)
      const lz = at.laser && at.laser.hit ? Math.hypot(at.laser.at[0] - to[0], at.laser.at[1] - to[1], at.laser.at[2] - to[2]) * 100 : null;
      rows.push({ d, up, right, to: shot.to, eye: c, laser: lz });
      console.log(`round ${i + 1}: ${d.toFixed(2)} m, ${up.toFixed(1)} cm up, ${right.toFixed(1)} cm right of the dot` + (lz !== null ? `; the laser's dot ${lz.toFixed(1)} cm from where it struck` : ''));
    }
    const mean = (f) => rows.reduce((a, r) => a + f(r), 0) / rows.length;
    const ups = rows.map((r) => r.up), rights = rows.map((r) => r.right);
    let spread = 0;
    for (const a of rows) for (const b of rows) spread = Math.max(spread, Math.hypot(a.up - b.up, a.right - b.right));
    console.log(`AIM ${mean((r) => r.d).toFixed(1)} m: mean ${mean((r) => r.up).toFixed(1)} cm up, ${mean((r) => r.right).toFixed(1)} cm right; up ${Math.min(...ups).toFixed(1)} to ${Math.max(...ups).toFixed(1)}, right ${Math.min(...rights).toFixed(1)} to ${Math.max(...rights).toFixed(1)}; group ${spread.toFixed(1)} cm across (${rows.length} rounds)`);
    const lzs = rows.filter((r) => r.laser !== null).map((r) => r.laser);
    if (lzs.length) console.log(`LASER ${mean((r) => r.d).toFixed(1)} m: its dot ${Math.min(...lzs).toFixed(1)} to ${Math.max(...lzs).toFixed(1)} cm from where the round struck (${lzs.length} rounds)`);
    fs.writeFileSync(path.join(outDir, 'aim.json'), JSON.stringify(rows, null, 1));
  }
  if (what === 'kick') {
    // kick <port> <out dir>: each gun carried in turn (PLAY_GUNS), down the sights, level: one
    // shot, the view sampled every frame: how far it climbs, how much stays, how long the rest
    // takes to ease back (to a tenth of it); and the view down the sights.
    await page.evaluate(() => { window.__play.setYaw(-Math.PI / 2); window.__play.look(0); window.__play.aim(true); });
    const kinds = (await page.evaluate(() => window.__play.gunState().carried)).length;
    for (let n = 0; n < kinds; n++) {
      await sleep(1500);
      await page.evaluate(() => { window.__play.look(0); });
      await sleep(600);
      const g = await page.evaluate(() => window.__play.gunState());
      await page.evaluate(() => {
        window.__kick = []; const t0 = performance.now();
        const f = () => { window.__kick.push([performance.now(), window.__play.view()[1]]); if (performance.now() - t0 < 2400) requestAnimationFrame(f); };
        requestAnimationFrame(f);
      });
      await sleep(300);
      // (the view read at the click itself, before any frame eases it)
      const [t, b, peak] = await page.evaluate(() => {
        const b = window.__play.view()[1];
        document.dispatchEvent(new MouseEvent('mousedown', { button: 0 }));
        document.dispatchEvent(new MouseEvent('mouseup', { button: 0 }));
        return [performance.now(), b, window.__play.view()[1]];
      });
      await sleep(2200);
      const k = await page.evaluate(() => window.__kick);
      const after = [[t, peak], ...k.filter((q) => q[0] > t)];
      const end = after[after.length - 1][1], rest = peak - end;
      // (the time the eased part is down to a tenth, between the frames either side of it,
      // as it eases: exponentially)
      let back = null;
      for (let i = 1; i < after.length && back === null; i++) {
        const r0 = after[i - 1][1] - end, r1 = after[i][1] - end;
        if (r1 <= 0.1 * rest && r0 > 0.1 * rest && r1 > 0) back = [after[i - 1][0] + (after[i][0] - after[i - 1][0]) * Math.log(r0 / (0.1 * rest)) / Math.log(r0 / r1)];
      }
      const frames = after.length / ((after[after.length - 1][0] - after[0][0]) / 1000);
      const zoom = Math.tan(36 * Math.PI / 180) / Math.tan(g.fov * Math.PI / 360);
      console.log(`KICK ${g.carried[0]}: the view climbs ${(peak - b).toFixed(4)} rad at once, ${(end - b).toFixed(4)} rad stays; the rest back to a tenth in ${back ? ((back[0] - t) / 1000).toFixed(3) : '?'} s (${frames.toFixed(0)} frames a second); down the sights ${g.fov.toFixed(1)} degrees, ${zoom.toFixed(2)} times, the scope ${g.scope}`);
      await page.evaluate(() => { window.__play.swap(); });
    }
  }
  if (what === 'cost') {
    // cost <port> <out dir>: when the city's light was baked (from the page's start), its lights
    // and triangles, the things in the world; and what a frame draws from set views
    await page.waitForFunction(() => window.__play.baked, null, { timeout: 120000 });
    const baked = await page.evaluate(() => performance.now());
    const info = await page.evaluate(() => ({ lights: window.__play.lights, tris: window.__play.triangles, objs: window.__play.objs() }));
    console.log(`COST baked by ${(baked / 1000).toFixed(1)} s; ${info.lights} lights, the city ${info.tris} triangles, ${info.objs} things`);
    const views = { line: [146.1, 1.72, 73, 246, 1.5, 73], above: [118, 45, 30, 200, 0, 85], hall: [143.5, 1.7, 103, 176, 1.4, 103], town: [-39, 1.7, -26, 140, 1.5, 80] };
    for (const [name, c] of Object.entries(views)) {
      await page.evaluate((c) => window.__play.cam(c), c);
      await sleep(1500);
      const r = [];
      for (let i = 0; i < 8; i++) { await sleep(120); r.push(await page.evaluate(() => window.__play.render())); }
      await page.screenshot({ path: path.join(outDir, 'cost-' + name + '.png') });
      console.log(`COST ${name}: ${Math.min(...r.map((q) => q.calls))} to ${Math.max(...r.map((q) => q.calls))} draw calls, ${Math.min(...r.map((q) => q.triangles))} to ${Math.max(...r.map((q) => q.triangles))} triangles`);
    }
  }
  if (what === 'fire') {
    // fire <port> <out dir> <name> <yaw> <pitch> [aim] [swaps]: a picture at the shot, and one
    // in the middle of the R after it (the shotgun's pump)
    const [name, yawS, pitchS, aimS, swapS] = process.argv.slice(5);
    await page.evaluate(([y, p, a, sw]) => { window.__play.setYaw(y); window.__play.look(p); window.__play.aim(a); for (let i = 0; i < sw; i++) window.__play.swap(); }, [Number(yawS), Number(pitchS), aimS === 'aim', Number(swapS || 0)]);
    await sleep(2500);
    await page.evaluate(([y, p]) => { window.__play.setYaw(y); window.__play.look(p); }, [Number(yawS), Number(pitchS)]);
    await sleep(800);
    await click();
    await page.screenshot({ path: path.join(outDir, name + '-shot.png') });
    await sleep(500);
    await page.evaluate(() => window.__play.reload());
    await sleep(260);
    await page.screenshot({ path: path.join(outDir, name + '-r.png') });
    await sleep(1500);
    const evs = await page.evaluate(() => window.__got.map((g) => g.e.k));
    const n = {}; for (const k of evs) n[k] = (n[k] || 0) + 1;
    console.log(`FIRE ${name}: events ${JSON.stringify(n)}; in hand ${JSON.stringify(await page.evaluate(() => window.__play.gunState()))}`);
  }
  if (what === 'env') {
    // env <port> <out dir>: the sounds of working the guns, made offline: the level each 5 ms,
    // where it peaks (ms from its start, its share of the loudest), from when to when it is
    // above a hundredth of its loudest
    const which = process.argv[5] ? process.argv[5].split(',') : null;
    for (const [name, secs, arg] of [['pump', 1.2, true], ['loaded', 0.4], ['bolt', 1.1, true], ['shotgun', 2.2, 1], ['rifle', 2.4, 1], ['zap', 0.5], ['shield_hit', 0.5], ['jolt', 0.4]].filter((q) => !which || which.includes(q[0]))) {
      const e = await page.evaluate(([n, s, a]) => window.__envelope(n, s, a), [name, secs, arg]);
      console.log(`ENV ${name}: peaks ${JSON.stringify(e.peaks)}; heard from ${e.from} to ${e.to} ms; loudest ${e.top}`);
    }
  }
  if (what === 'anim') {
    // anim <port> <out dir> <name> <swaps>: the gun in hand at points of its working (the
    // shotgun's pump and a shell going in; the rifle's bolt), pictures
    const [name, swapS] = process.argv.slice(5);
    await page.evaluate(() => { window.__play.setYaw(-Math.PI / 2); window.__play.look(-0.05); });
    for (let i = 0; i < Number(swapS || 0); i++) { await page.evaluate(() => window.__play.swap()); await sleep(800); }
    await sleep(1500);
    for (const q of [0.1, 0.38, 0.6, 0.85]) {
      await page.evaluate((q) => { window.__animQ = q; }, q);
      await sleep(400);
      await page.screenshot({ path: path.join(outDir, `${name}-${q}.png`), clip: { x: 320, y: 240, width: 960, height: 480 } });
    }
    await page.evaluate(() => { window.__animQ = null; });
    if (name === 'shotgun') {
      await page.evaluate(() => { window.__loadQ = 0.5; });
      await sleep(400);
      await page.screenshot({ path: path.join(outDir, `${name}-load.png`), clip: { x: 640, y: 300, width: 640, height: 420 } });
      await page.evaluate(() => { window.__loadQ = null; });
    }
  }
  if (what === 'lane') {
    // lane <port> <out dir> <shots>: from where you stand, a round at the nearest paper's
    // middle each time (and one aside), then the paper and the board above you
    const n = Number(process.argv[5] || 5);
    const aimAt = async (at) => page.evaluate((at) => { const c = window.__play.camPos(); const dx = at[0] - c[0], dy = at[1] - c[1], dz = at[2] - c[2]; window.__play.setYaw(Math.atan2(-dx, -dz)); window.__play.look(Math.atan2(dy, Math.hypot(dx, dz))); }, at);
    const paper = await page.evaluate(() => window.__paperNear());
    await page.evaluate(() => window.__play.aim(true));
    for (let i = 0; i < n; i++) {
      const off = i === n - 1 ? 0.12 : (i % 2 ? 0.03 : -0.03);
      await aimAt([paper[0], paper[1] + off, paper[2] + (i % 3 - 1) * 0.02]);
      await sleep(500);
      await click();
      await sleep(400);
    }
    await sleep(800);
    await aimAt(paper);
    await sleep(600);
    await page.screenshot({ path: path.join(outDir, 'paper.png') });
    // (the paper close, from a metre before it)
    await page.evaluate((p) => window.__play.cam([p[0] - 1.0, p[1], p[2], p[0], p[1], p[2]]), paper);
    await sleep(500);
    await page.screenshot({ path: path.join(outDir, 'paper-close.png'), clip: { x: 340, y: 60, width: 600, height: 600 } });
    await page.evaluate(() => window.__play.cam(null));
    const b = await page.evaluate(() => window.__boards);
    console.log(`LANE boards: ${JSON.stringify(Object.values(b).filter((q) => q.shots > 0))}`);
    await page.evaluate(() => { window.__play.aim(false); window.__play.look(0.55); });
    await sleep(900);
    await page.screenshot({ path: path.join(outDir, 'board.png') });
  }
  if (what === 'saber') {
    // saber <port> <out dir>: the sword out, a zap (a right click), then the shield held (the
    // right button down), pictures of each and what the frame drew
    const [yawS, pitchS] = process.argv.slice(5);
    await page.evaluate(([y, p]) => { window.__play.slot(2); window.__play.setYaw(y); window.__play.look(p); }, [Number(yawS || Math.PI / 2), Number(pitchS || -0.02)]);
    await sleep(1500);
    const before = await page.evaluate(() => window.__play.render());
    const right = (down) => page.evaluate((d) => document.dispatchEvent(new MouseEvent(d ? 'mousedown' : 'mouseup', { button: 2 })), down);
    await page.evaluate(() => { window.__boltHold = true; });
    await right(true); await right(false);
    let zap = null;
    for (let w = 0; w < 40 && !zap; w++) { await sleep(10); zap = await page.evaluate(() => { const g = window.__got.filter((q) => q.e.k === 'zap'); return g.length ? g[g.length - 1].e : null; }); }
    await page.screenshot({ path: path.join(outDir, 'zap.png') });
    console.log(`SABER zap: ${JSON.stringify(zap)}`);
    await page.evaluate(() => { window.__boltHold = false; });
    await sleep(1200);
    await right(true);
    await sleep(900);
    await page.screenshot({ path: path.join(outDir, 'shield.png') });
    const during = await page.evaluate(() => window.__play.render());
    await sleep(1500);
    await page.screenshot({ path: path.join(outDir, 'shield-late.png') });
    await right(false);
    const evs = await page.evaluate(() => { const n = {}; for (const g of window.__got) if (['zap', 'shield', 'shield_on', 'shield_off'].includes(g.e.k)) n[g.e.k] = (n[g.e.k] || 0) + 1; return n; });
    console.log(`SABER events ${JSON.stringify(evs)}; draw calls ${before.calls} before, ${during.calls} with the shield up`);
  }
  if (what === 'zaplight') {
    // zaplight <port> <out dir>: the sword out; pictures without and with a zap's light held
    // where it struck; then the frame's own time with none in flight and with three at once
    // (made on the page, a fresh three every 250 ms), 4 s each, twice, alternating
    await page.evaluate(() => { window.__play.slot(2); window.__play.setYaw(0); window.__play.look(-0.12); });
    await sleep(2500);
    await page.screenshot({ path: path.join(outDir, 'dark.png') });
    const right = (down) => page.evaluate((d) => document.dispatchEvent(new MouseEvent(d ? 'mousedown' : 'mouseup', { button: 2 })), down);
    await page.evaluate(() => { window.__boltHold = true; });
    await right(true); await right(false);
    await sleep(700);
    console.log('ZAPLIGHT zap', JSON.stringify(await page.evaluate(() => { const g = window.__got.filter((q) => q.e.k === 'zap'); return g.length ? g[g.length - 1].e : null; })), 'lights', JSON.stringify(await page.evaluate(() => window.__sabreLights())));
    await page.screenshot({ path: path.join(outDir, 'lit.png') });
    await page.evaluate(() => { window.__boltHold = false; });
    await sleep(800);
    const median = (a) => { const b = [...a].sort((x, y) => x - y); return b[Math.floor(b.length / 2)]; };
    const p90 = (a) => { const b = [...a].sort((x, y) => x - y); return b[Math.floor(b.length * 0.9)]; };
    for (let round = 0; round < 2; round++) {
      for (const n of [0, 3]) {
        await page.evaluate(() => { window.__frameMs.length = 0; });
        const t0 = Date.now(), calls = [];
        while (Date.now() - t0 < 4000) {
          if (n) await page.evaluate((n) => { const c = window.__play.camPos(); for (let i = 0; i < n; i++) { const a = -0.6 + 0.6 * i; window.__play.fx({ k: 'zap', by: 999, at: c, from: [c[0] + 0.3, c[1] - 0.3, c[2] - 0.3], to: [c[0] + 12 * Math.sin(a), 0.05, c[2] - 12 * Math.cos(a)], hit: true }); } }, n);
          calls.push((await page.evaluate(() => window.__play.render())).calls);
          await sleep(250);
        }
        const ms = await page.evaluate(() => window.__frameMs.slice());
        console.log(`FRAME ${n} zaps every 250 ms: the frame's own time ${median(ms).toFixed(2)} ms median, ${p90(ms).toFixed(2)} at the 90th, over ${ms.length} frames; draw calls ${Math.min(...calls)} to ${Math.max(...calls)}`);
      }
    }
  }
  if (what === 'colours') {
    // colours <port> <out dir>: a second page joins (PLAY_START=a;b puts them face to face);
    // the first picks a colour beside a name, the second keeps the one given; each reads back
    // what it was told and draws: the other's name tag, lit blade, zap and its light, shield;
    // pictures of the first from the second, its body accented and tinted, moonlit and dark
    // (its own browser: a second page in the first is a tab behind, its frames and inputs held back)
    const browserB = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
    const pageB = await browserB.newPage({ viewport: { width: 1280, height: 720 } });
    pageB.on('pageerror', (e) => console.log('page B error:', e.message));
    await pageB.addInitScript(() => { Object.defineProperty(document, 'pointerLockElement', { get: () => document.getElementById('view') }); });
    await pageB.goto(`http://127.0.0.1:${port}/`);
    await pageB.waitForFunction(() => window.__play && window.__play.snaps() > 10 && window.__play.me() && window.__play.baked, null, { timeout: 180000 });
    await pageB.evaluate(() => { document.getElementById('lock').hidden = true; });
    const ids = [await page.evaluate(() => window.__play.you()), await pageB.evaluate(() => window.__play.you())];
    console.log('COLOURS given', JSON.stringify(await page.evaluate(() => window.__colours().told)), 'ids', ids);
    const pick = (pg, name, colour) => pg.evaluate(([n, c]) => {
      const nm = document.getElementById('name'); nm.value = n; nm.dispatchEvent(new Event('change'));
      if (c) { const el = document.getElementById('colour'); el.value = c; el.dispatchEvent(new Event('input')); }
    }, [name, colour]);
    await pick(page, 'alpha', '#ffaa22');
    await pick(pageB, 'bravo', null);
    await sleep(1500);
    const a = await page.evaluate(() => window.__colours()), b = await pageB.evaluate(() => window.__colours());
    console.log('COLOURS told A', JSON.stringify(a.told), 'B', JSON.stringify(b.told), 'A blade', a.blade, 'A picker', a.picker, 'B picker', b.picker);
    // face to face: A at the first spot looking +z, B at the second looking -z
    await page.evaluate(() => { window.__play.slot(2); window.__play.setYaw(Math.PI); window.__play.look(0); });
    await pageB.evaluate(() => { window.__play.setYaw(0); window.__play.look(-0.08); });
    await sleep(1500);
    console.log('COLOURS B tags', JSON.stringify((await pageB.evaluate(() => window.__colours())).tags), 'A tags', JSON.stringify((await page.evaluate(() => window.__colours())).tags));
    await page.evaluate(() => window.__play.grab(true));
    // (until B is told of it: A's page and the server are slow under load)
    const t0 = Date.now();
    while (Date.now() - t0 < 10000 && !(await pageB.evaluate(() => window.__otherBlades().length))) await sleep(200);
    console.log(`COLOURS B told of A's blade ${Date.now() - t0} ms after A held the button`);
    console.log('COLOURS B sees blades', JSON.stringify(await pageB.evaluate(() => window.__otherBlades())), 'A holds', JSON.stringify(await page.evaluate(() => ({ tool: window.__play.gunState().tool, blade: window.__play.blade(), players: window.__play.players().map((q) => [q.id, q.tool, q.mode, !!q.blade]) }))), 'B has', JSON.stringify(await pageB.evaluate(() => window.__play.players().map((q) => [q.id, q.tool, q.mode, !!q.blade]))));
    for (const [moon, when] of [[0.3, 'moon'], [0.9, 'dark']]) {
      await pageB.evaluate((t) => window.__play.moon(t), moon);
      for (const mode of when === 'moon' ? ['accent', 'full', 'torso'] : ['accent', 'full']) {
        await pageB.evaluate((m) => window.__tintMode(m), mode);
        await sleep(700);
        await pageB.screenshot({ path: path.join(outDir, `${mode}-${when}.png`) });
      }
    }
    await pageB.evaluate(() => window.__tintMode('accent'));
    await page.evaluate(() => window.__play.grab(false));
    await sleep(800);
    const right = (pg, down) => pg.evaluate((d) => document.dispatchEvent(new MouseEvent(d ? 'mousedown' : 'mouseup', { button: 2 })), down);
    await pageB.evaluate(() => { window.__boltHold = true; });
    // (A's zap aside, at the ground beside B, so B sees it go by and light the ground)
    await page.evaluate(() => { window.__play.setYaw(Math.PI + 0.45); window.__play.look(-0.3); });
    await sleep(600);
    await right(page, true); await right(page, false);
    const until = async (pg, f, most) => { const t = Date.now(); while (Date.now() - t < most && !(await pg.evaluate(f))) await sleep(150); return Date.now() - t; };
    console.log(`COLOURS B told of A's zap ${await until(pageB, () => window.__colours().bolts.some((b) => b.light), 6000)} ms after the click`);
    console.log('COLOURS A sent', await page.evaluate(() => { const j = JSON.parse(window.__lastSent || '{}'); return JSON.stringify({ throws: j.throws, guard: j.guard, slot: j.slot, grab: j.grab, me: (({ id, tool, mode }) => ({ id, tool, mode }))(window.__play.me()) }); }));
    console.log('COLOURS B sees zap', JSON.stringify((await pageB.evaluate(() => window.__colours())).bolts), 'A was told of', JSON.stringify(await page.evaluate(() => window.__got.filter((g) => g.e.k === 'zap').map((g) => g.e.by))));
    await pageB.screenshot({ path: path.join(outDir, 'zap-seen.png') });
    await pageB.evaluate(() => { window.__boltHold = false; });
    await sleep(1000);
    await page.evaluate(() => { window.__play.setYaw(Math.PI); window.__play.look(-0.1); });
    await right(page, true);
    console.log(`COLOURS B shown A's shield ${await until(pageB, () => window.__colours().shields.length, 6000)} ms after A held the button; A its own ${await until(page, () => window.__colours().shields.length, 3000)} ms`);
    const told = (pg) => pg.evaluate(() => { const n = {}; for (const g of window.__got || []) if (['shield', 'shield_on', 'shield_off', 'zapped'].includes(g.e.k)) n[g.e.k] = (n[g.e.k] || 0) + 1; return n; });
    console.log('COLOURS B sees shield', JSON.stringify((await pageB.evaluate(() => window.__colours())).shields), 'A own shield', JSON.stringify((await page.evaluate(() => window.__colours())).shields), 'A told', JSON.stringify(await told(page)), 'accents', JSON.stringify((await pageB.evaluate(() => window.__colours())).accents));
    await pageB.screenshot({ path: path.join(outDir, 'shield-seen.png') });
    await right(page, false);
    await page.screenshot({ path: path.join(outDir, 'a-sees-b.png') });
    await browserB.close();
  }
  if (what === 'pvp') {
    // pvp <port> <out dir>: a second page joins 1.5 m before the first (PLAY_START=a;b); the
    // first, alpha, lights the sword and swings it across the second, bravo, at about 230
    // degrees a second; then whether bravo died, and the deaths board as each page shows it
    const browserB = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
    const pageB = await browserB.newPage({ viewport: { width: 1280, height: 720 } });
    pageB.on('pageerror', (e) => console.log('page B error:', e.message));
    await pageB.addInitScript(() => { Object.defineProperty(document, 'pointerLockElement', { get: () => document.getElementById('view') }); });
    await pageB.goto(`http://127.0.0.1:${port}/`);
    await pageB.waitForFunction(() => window.__play && window.__play.snaps() > 10 && window.__play.me() && window.__play.baked, null, { timeout: 180000 });
    await pageB.evaluate(() => { document.getElementById('lock').hidden = true; });
    const named = (pg, n) => pg.evaluate((n) => { const nm = document.getElementById('name'); nm.value = n; nm.dispatchEvent(new Event('change')); }, n);
    await named(page, 'alpha'); await named(pageB, 'bravo');
    await page.evaluate(() => { window.__play.slot(2); window.__play.setYaw(0); window.__play.look(-0.27); });
    await pageB.evaluate(() => { window.__play.setYaw(Math.PI); window.__play.look(0); });
    await sleep(2000);
    const until = async (pg, f, most) => { const t = Date.now(); while (Date.now() - t < most && !(await pg.evaluate(f))) await sleep(150); return Date.now() - t; };
    console.log('PVP before', JSON.stringify(await pageB.evaluate(() => (({ id, mode, feet }) => ({ id, mode, feet }))(window.__play.me()))), 'alpha', JSON.stringify(await page.evaluate(() => (({ id, mode, tool, feet }) => ({ id, mode, tool, feet }))(window.__play.me()))));
    // the blade out to the left of bravo, then across to the right in 0.6 s
    await page.evaluate(() => { window.__play.setYaw(1.22); window.__play.grab(true); });
    await sleep(1500);
    await page.evaluate(async () => {
      const t1 = performance.now();
      while (performance.now() - t1 < 600) { window.__play.setYaw(1.22 - 2.44 * (performance.now() - t1) / 600); await new Promise((r) => setTimeout(r, 8)); }
      window.__play.setYaw(-1.22);
    });
    const t = await until(pageB, () => window.__play.me() && window.__play.me().mode === 3, 8000);
    const deadB = await pageB.evaluate(() => window.__play.me() && window.__play.me().mode === 3);
    console.log(`PVP bravo dead ${deadB} (${t} ms after the swing)`);
    await page.evaluate(() => window.__play.grab(false));
    await pageB.screenshot({ path: path.join(outDir, 'bravo-dead.png') });
    await sleep(1500);
    const board = (pg) => pg.evaluate(() => [...document.querySelectorAll('#board tr')].map((tr) => [...tr.cells].map((c) => c.textContent).join(' | ')));
    console.log('PVP board on alpha', JSON.stringify(await board(page)));
    console.log('PVP board on bravo', JSON.stringify(await board(pageB)));
    await page.evaluate(() => { document.getElementById('lock').hidden = false; });
    await sleep(500);
    await page.screenshot({ path: path.join(outDir, 'board-alpha.png') });
    await browserB.close();
  }
  if (what === 'swing') {
    // swing <port> <out dir> [label]: the sword lit; the look stepped 0.6 rad to the left and
    // held; then figure-eights of the look (yaw 0.6 sin(2 pi f t), pitch 0.25 sin(4 pi f t))
    // at 0.3, 0.7 and 1.2 Hz, 4 s each, driven each frame on the page as a mouse would; every
    // frame's look, the blade's tip as drawn and as the server last told it, saved as JSON,
    // with pictures mid-arc
    const label = process.argv[5] || 'swing';
    await page.evaluate(() => { window.__play.slot(2); window.__play.setYaw(0); window.__play.look(0); });
    await sleep(1500);
    await page.evaluate(() => window.__play.grab(true));
    await sleep(1500);
    const runs = {};
    const drive = (kind, f, secs, shots) => page.evaluate(([kind, f, secs, shots]) => new Promise((done) => {
      window.__swingRec = [];
      const t0 = performance.now(), pics = [];
      const step = () => {
        const t = (performance.now() - t0) / 1000;
        if (kind === 'step') { window.__play.setYaw(t < 0.5 ? 0 : 0.6); window.__play.look(0); }
        else { window.__play.setYaw(0.6 * Math.sin(2 * Math.PI * f * t)); window.__play.look(0.25 * Math.sin(4 * Math.PI * f * t)); }
        if (t < secs) requestAnimationFrame(step); else { const r = window.__swingRec; window.__swingRec = null; done(r); }
      };
      requestAnimationFrame(step);
    }), [kind, f, secs, shots]);
    runs.step = await drive('step', 0, 1.5);
    await sleep(500);
    for (const [name, f] of [['slow', 0.3], ['medium', 0.7], ['fast', 1.2]]) {
      // (pictures where the look turns fastest: to the left at the start of a cycle, to the
      // right half a cycle on)
      const rec = drive('eight', f, Math.max(4, 3 / f));
      await sleep(Math.round((2 / f) * 1000));
      await page.screenshot({ path: path.join(outDir, `${label}-${name}-a.png`) });
      await sleep(Math.round((0.5 / f) * 1000));
      await page.screenshot({ path: path.join(outDir, `${label}-${name}-b.png`) });
      runs[name] = await rec;
      await sleep(500);
    }
    fs.writeFileSync(path.join(outDir, `${label}.json`), JSON.stringify(runs));
    console.log(`SWING ${label}: frames recorded`, Object.fromEntries(Object.entries(runs).map(([k, v]) => [k, v.length])));
  }
  if (what === 'swingseen') {
    // swingseen <port> <out dir>: a second page 4 m before the first (PLAY_START=a;b), facing
    // it; the first lights the sword and draws medium figure-eights (0.7 Hz) for 5 s; the
    // first's blade tip as it draws it and the second's drawing of it, each frame, by the clock
    const browserB = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
    const pageB = await browserB.newPage({ viewport: { width: 1280, height: 720 } });
    await pageB.addInitScript(() => { Object.defineProperty(document, 'pointerLockElement', { get: () => document.getElementById('view') }); });
    await pageB.goto(`http://127.0.0.1:${port}/`);
    await pageB.waitForFunction(() => window.__play && window.__play.snaps() > 10 && window.__play.me() && window.__play.baked, null, { timeout: 180000 });
    await pageB.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.setYaw(Math.PI); window.__play.look(0); });
    await page.evaluate(() => { window.__play.slot(2); window.__play.setYaw(0); window.__play.look(0); });
    await sleep(1500);
    await page.evaluate(() => window.__play.grab(true));
    await sleep(1500);
    const seen = pageB.evaluate(() => new Promise((done) => {
      const rec = [], t0 = performance.now();
      const step = () => { const b = window.__otherBlades()[0]; if (b && b.tip) rec.push({ t: Date.now(), tip: b.tip }); if (performance.now() - t0 < 6500) requestAnimationFrame(step); else done(rec); };
      requestAnimationFrame(step);
    }));
    const drawing = page.evaluate(() => new Promise((done) => {
      window.__swingRec = [];
      const t0 = performance.now();
      const step = () => {
        const t = (performance.now() - t0) / 1000;
        window.__play.setYaw(0.6 * Math.sin(2 * Math.PI * 0.7 * t)); window.__play.look(0.25 * Math.sin(4 * Math.PI * 0.7 * t));
        if (t < 5) requestAnimationFrame(step); else { const r = window.__swingRec; window.__swingRec = null; done(r); }
      };
      requestAnimationFrame(step);
    }));
    // (the other's view of it, mid-arc: two cycles and a half on, turning right fastest)
    await sleep(Math.round(2.5 / 0.7 * 1000));
    await pageB.screenshot({ path: path.join(outDir, 'seen-by-other.png') });
    const drawn = await drawing, other = await seen;
    fs.writeFileSync(path.join(outDir, 'seen.json'), JSON.stringify({ drawn, other }));
    console.log(`SWINGSEEN frames: drawn ${drawn.length}, seen ${other.length}`);
    await browserB.close();
  }
  if (what === 'poses') {
    // poses <port> <out dir> [label]: the sword lit, the swing held at a row of angles (to the
    // left, the right, up and down) and pictured, one contact sheet
    const label = process.argv[5] || 'poses';
    await page.evaluate(() => { window.__play.slot(2); window.__play.setYaw(0); window.__play.look(0); });
    await sleep(1500);
    await page.evaluate(() => window.__play.grab(true));
    await sleep(1200);
    const shots = [];
    for (const [y, p] of [[0, 0], [30, 0], [60, 0], [90, 0], [115, 0], [-30, 0], [-60, 0], [-90, 0], [-115, 0], [0, 40], [0, -40], [60, 30]]) {
      await page.evaluate(([y, p]) => { window.__swingHold = [y * Math.PI / 180, p * Math.PI / 180]; }, [y, p]);
      await sleep(400);
      const f = path.join(outDir, `${label}-${y}-${p}.png`);
      await page.screenshot({ path: f });
      shots.push(f);
    }
    await page.evaluate(() => { window.__swingHold = null; });
    console.log('POSES', shots.length);
  }
  if (what === 'look') {
    // look <port> <out dir> <name> <yaw> <pitch> [aim] [swaps]: a picture, and what the frame drew
    const [name, yawS, pitchS, aimS, swapS] = process.argv.slice(5);
    await page.evaluate(([y, p, a, sw]) => { window.__play.setYaw(y); window.__play.look(p); window.__play.aim(a); for (let i = 0; i < sw; i++) window.__play.swap(); }, [Number(yawS), Number(pitchS), aimS === 'aim', Number(swapS || 0)]);
    await sleep(2500);
    await page.evaluate(([y, p]) => { window.__play.setYaw(y); window.__play.look(p); }, [Number(yawS), Number(pitchS)]);
    await sleep(800);
    await page.screenshot({ path: path.join(outDir, name + '.png') });
    const info = await page.evaluate(() => ({ r: window.__play.render(), lights: window.__play.lights, tris: window.__play.triangles, g: window.__play.gunState() }));
    console.log(`LOOK ${name}: ${info.r.calls} draw calls, ${info.r.triangles} triangles drawn; the city ${info.tris} triangles, ${info.lights} lights; in hand ${JSON.stringify(info.g)}`);
  }
  // (D-91: the gun named in hand, swapping round what is carried)
  const hold = async (name) => {
    for (let i = 0; i < 4; i++) {
      if ((await page.evaluate(() => window.__play.gunState().carried[0])) === name) return true;
      await page.evaluate(() => window.__play.swap());
      await sleep(900);
    }
    return false;
  };
  // one shot as a player fires it (clicked again if the server did not fire, a click too soon
  // after the last on a loaded machine), the action worked after it by R if it is worked by hand
  const until = async (k, since, ms) => {
    for (let w = 0; w < ms / 50; w++) { if ((await mine(k, since)).length) return true; await sleep(50); }
    return false;
  };
  // (the rifle fires only down its scope, D-106: it is raised for the click and let down after)
  const scoped = async (name, on) => { if (name !== 'rifle') return; await page.evaluate((s) => window.__play.aim(s), on); if (on) await sleep(700); };
  const fire = async (name, work = true) => {
    await scoped(name, true);
    for (let i = 0; i < 6; i++) { const t = await click(); if (await until('shot', t, 800)) break; }
    await sleep(250);
    await scoped(name, false);
    if (work && name !== 'pistol') {
      for (let i = 0; i < 4; i++) { const t = await page.evaluate(() => { window.__play.reload(); return performance.now(); }); if (await until('pumped', t, 2500)) break; }
      await sleep(150);
    }
  };
  // (where `rounds` and `strip` look: YAW=radians, along -x unless said)
  const lookYaw = Number(process.env.YAW ?? -Math.PI / 2);
  if (what === 'rounds') {
    // rounds <port> <out dir>: each gun carried in turn (PLAY_GUNS), from the hip and down the
    // sights, full, then after four shots and after seven: what the page holds and draws (D-91)
    await page.evaluate(() => { for (const el of document.querySelectorAll('.dev')) el.hidden = true; });
    for (const name of await page.evaluate(() => window.__play.gunState().carried.slice())) {
      await hold(name);
      const view = async (n) => {
        await page.evaluate((y) => { window.__play.setYaw(y); window.__play.look(-0.05); window.__play.aim(false); }, lookYaw);
        await sleep(1300);
        await page.screenshot({ path: path.join(outDir, `${name}-${n}-hip.png`) });
        const g = await page.evaluate(() => ({ g: window.__play.gunState(), r: window.__play.render() }));
        await page.evaluate(() => window.__play.aim(true));
        await sleep(1300);
        await page.screenshot({ path: path.join(outDir, `${name}-${n}-sights.png`) });
        await page.evaluate(() => window.__play.aim(false));
        console.log(`ROUNDS ${name} after ${n} shots: in it ${g.g.rounds} of ${g.g.cap} (magazine or tube ${g.g.mag}, chambered ${g.g.ready}), ${g.g.spare} spare; ${g.r.calls} draw calls from the hip`);
      };
      await view(0);
      for (let i = 0; i < 4; i++) await fire(name);
      await view(4);
      for (let i = 0; i < 3; i++) await fire(name);
      await view(7);
      // and one more click: dry
      await scoped(name, true);
      const t = await click();
      await sleep(400);
      await scoped(name, false);
      const dry = await page.evaluate((t) => window.__got.filter((g) => g.t > t && g.e.k === 'dry').length, t);
      console.log(`ROUNDS ${name}: an eighth click, ${dry} dry`);
      // R until it is full again (each press when the gun is idle, held until it is done, D-195)
      for (let i = 0; i < 6 && (await page.evaluate(() => { const g = window.__play.gunState(); return g.rounds < g.cap || (g.tool !== 3 && !g.ready); })); i++) {
        const t = await page.evaluate(() => { window.__play.holdR(true); return performance.now(); });
        for (let w = 0; w < 160; w++) {
          await sleep(50);
          const done = await page.evaluate((t) => window.__got.some((g) => g.t > t && g.e.by === window.__play.me().id && ['reloaded', 'pumped'].includes(g.e.k)) || window.__got.some((g) => g.t > t && g.e.k === 'loaded' && g.e.by === window.__play.me().id && g.e.mag + (g.e.ready ? 1 : 0) >= g.e.cap), t);
          if (done) break;
        }
        await page.evaluate(() => window.__play.holdR(false));
        await sleep(300);
      }
      console.log(`ROUNDS ${name}: reloaded, ${JSON.stringify(await page.evaluate(() => window.__play.gunState()))}`);
    }
  }
  if (what === 'strip') {
    // strip <port> <out dir> <pump|load|reload|bolt> <gun>: the gun held at points of its working,
    // pictures (D-91): the shotgun's pump and a shell going in, a magazine changed, the bolt
    const [which, name] = process.argv.slice(5);
    await page.evaluate((y) => { for (const el of document.querySelectorAll('.dev')) el.hidden = true; window.__play.setYaw(y); window.__play.look(-0.05); }, lookYaw);
    await hold(name);
    await sleep(1200);
    const shots = which === 'pump' || which === 'bolt' ? 1 : 4;
    for (let i = 0; i < shots; i++) await fire(name, !(i === shots - 1 && (which === 'pump' || which === 'bolt')));
    const qs = { pump: [0, 0.1, 0.2, 0.3, 0.36, 0.45, 0.6, 0.75, 0.88, 1.0], bolt: [0, 0.1, 0.3, 0.45, 0.6, 0.75, 0.9, 1.0], load: [0.1, 0.25, 0.4, 0.55, 0.7, 0.85, 0.99], reload: [0.05, 0.15, 0.25, 0.35, 0.5, 0.65, 0.8, 0.95] }[which];
    if (which === 'pump' || which === 'bolt') await page.evaluate(() => window.__gunAnim({ feeds: true }));
    if (which === 'load') await page.evaluate(() => window.__gunAnim({ loadMag: window.__play.gunState().mag }));
    console.log(`STRIP ${which} ${name}: from ${JSON.stringify(await page.evaluate(() => window.__play.gunState()))}`);
    for (const q of qs) {
      await page.evaluate(([w, q]) => { if (w === 'load') window.__loadQ = q; else if (w === 'reload') window.__reloadQ = q; else window.__animQ = q; }, [which, q]);
      await sleep(which === 'load' && q === qs[0] ? 900 : 350);
      await page.screenshot({ path: path.join(outDir, `strip-${which}-${name}-${q}.png`) });
    }
    await page.evaluate(() => { window.__animQ = null; window.__loadQ = null; window.__reloadQ = null; window.__gunAnim({ feeds: false, loadMag: -1 }); });
  }
  if (what === 'frame') {
    // frame <port> <out dir> <label>: each gun carried in turn, from the hip down the lanes: the
    // frame's own time (median, 90th) over 4 s and what a frame draws
    await page.evaluate(() => { for (const el of document.querySelectorAll('.dev')) el.hidden = true; });
    const label = process.argv[5] || 'frame';
    const median = (a) => { const b = [...a].sort((x, y) => x - y); return b[Math.floor(b.length / 2)]; };
    const p90 = (a) => { const b = [...a].sort((x, y) => x - y); return b[Math.floor(b.length * 0.9)]; };
    for (const name of await page.evaluate(() => window.__play.gunState().carried.slice())) {
      await hold(name);
      await page.evaluate(() => { window.__play.setYaw(-Math.PI / 2); window.__play.look(-0.05); window.__play.aim(false); });
      await sleep(1500);
      await page.evaluate(() => { window.__frameMs.length = 0; });
      const calls = [];
      const t0 = Date.now();
      while (Date.now() - t0 < 4000) { calls.push((await page.evaluate(() => window.__play.render())).calls); await sleep(200); }
      const ms = await page.evaluate(() => window.__frameMs.slice());
      console.log(`FRAME ${label} ${name}: the frame's own time ${median(ms).toFixed(2)} ms median, ${p90(ms).toFixed(2)} at the 90th, over ${ms.length} frames; draw calls ${Math.min(...calls)} to ${Math.max(...calls)}`);
    }
    // and the gun put away (slot 2, the sword unlit): the same view without a gun
    await page.evaluate(() => window.__play.slot(2));
    await sleep(1500);
    await page.evaluate(() => { window.__frameMs.length = 0; });
    const calls = [];
    const t0 = Date.now();
    while (Date.now() - t0 < 4000) { calls.push((await page.evaluate(() => window.__play.render())).calls); await sleep(200); }
    const ms = await page.evaluate(() => window.__frameMs.slice());
    console.log(`FRAME ${label} none: the frame's own time ${median(ms).toFixed(2)} ms median, ${p90(ms).toFixed(2)} at the 90th, over ${ms.length} frames; draw calls ${Math.min(...calls)} to ${Math.max(...calls)}`);
  }
  if (what === 'dark') {
    // dark <port> <out dir> [colour]: the dark blade (D-90). A second page joins (PLAY_START=a;b,
    // B 3.5 m along +z from A); A picks `colour` (black) beside a name, lights the sword facing
    // B, zaps beside B and raises its shield; pictures from both, and what B is told and draws
    const colour = process.argv[5] || '#000000', tag = colour.slice(1);
    const browserB = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
    const pageB = await browserB.newPage({ viewport: { width: 1280, height: 720 } });
    pageB.on('pageerror', (e) => console.log('page B error:', e.message));
    await pageB.addInitScript(() => { Object.defineProperty(document, 'pointerLockElement', { get: () => document.getElementById('view') }); });
    await pageB.goto(`http://127.0.0.1:${port}/`);
    await pageB.waitForFunction(() => window.__play && window.__play.snaps() > 10 && window.__play.me() && window.__play.baked, null, { timeout: 180000 });
    for (const pg of [page, pageB]) await pg.evaluate(() => { document.getElementById('lock').hidden = true; for (const el of document.querySelectorAll('.dev')) el.hidden = true; });
    await page.evaluate((c) => { const nm = document.getElementById('name'); nm.value = 'dark'; nm.dispatchEvent(new Event('change')); const el = document.getElementById('colour'); el.value = c; el.dispatchEvent(new Event('input')); }, colour);
    await sleep(1500);
    console.log('DARK told', JSON.stringify(await pageB.evaluate(() => window.__colours().told)), 'A picker', await page.evaluate(() => window.__colours().picker));
    await page.evaluate(() => { window.__play.slot(2); window.__play.setYaw(Math.PI); window.__play.look(-0.05); });
    await pageB.evaluate(() => { window.__play.setYaw(0); window.__play.look(0.02); });
    await sleep(1200);
    await page.evaluate(() => window.__play.grab(true));
    const t0 = Date.now();
    while (Date.now() - t0 < 10000 && !(await pageB.evaluate(() => window.__otherBlades().length))) await sleep(200);
    // (the blade held out to the side, across B's view of the street)
    await page.evaluate(() => { window.__swingHold = [0.6, 0.35]; });
    await sleep(1200);
    console.log('DARK B sees', JSON.stringify(await pageB.evaluate(() => window.__otherBlades())), 'A own blade', JSON.stringify(await page.evaluate(() => window.__colours().blade)));
    for (const [moon, when] of [[0.3, 'moon'], [0.9, 'dark']]) {
      for (const pg of [page, pageB]) await pg.evaluate((t) => window.__play.moon(t), moon);
      await sleep(700);
      await pageB.screenshot({ path: path.join(outDir, `${tag}-seen-${when}.png`) });
      await page.screenshot({ path: path.join(outDir, `${tag}-own-${when}.png`) });
    }
    await page.evaluate(() => { window.__swingHold = null; window.__play.grab(false); });
    await sleep(800);
    const right = (pg, down) => pg.evaluate((d) => document.dispatchEvent(new MouseEvent(d ? 'mousedown' : 'mouseup', { button: 2 })), down);
    await pageB.evaluate(() => { window.__boltHold = true; });
    await page.evaluate(() => { window.__play.setYaw(Math.PI + 0.45); window.__play.look(-0.3); });
    await sleep(600);
    await right(page, true); await right(page, false);
    const until = async (pg, f, most) => { const t = Date.now(); while (Date.now() - t < most && !(await pg.evaluate(f))) await sleep(150); return Date.now() - t; };
    await until(pageB, () => window.__colours().bolts.some((b) => b.light), 6000);
    console.log('DARK B sees zap', JSON.stringify((await pageB.evaluate(() => window.__colours())).bolts));
    await pageB.screenshot({ path: path.join(outDir, `${tag}-zap-seen.png`) });
    await pageB.evaluate(() => { window.__boltHold = false; });
    await sleep(1000);
    await page.evaluate(() => { window.__play.setYaw(Math.PI); window.__play.look(-0.1); });
    await right(page, true);
    await until(pageB, () => window.__colours().shields.length, 6000);
    await sleep(400);
    console.log('DARK B sees shield', JSON.stringify((await pageB.evaluate(() => window.__colours())).shields), 'lights', JSON.stringify(await pageB.evaluate(() => window.__sabreLights())));
    await pageB.screenshot({ path: path.join(outDir, `${tag}-shield-seen.png`) });
    await right(page, false);
    await browserB.close();
  }
  if (what === 'glow') {
    // glow <port> <out dir> <colour>...: the light a lit blade gives (D-90): alone where it is
    // dark, the sword lit and held low, looking down at the ground before you; a picture for each
    // colour picked in turn, and the ground's brightness under the blade
    await page.evaluate(() => { document.getElementById('lock').hidden = true; for (const el of document.querySelectorAll('.dev')) el.hidden = true; window.__play.moon(0.9); });
    await page.evaluate(() => { window.__play.slot(2); window.__play.setYaw(0); window.__play.look(-0.75); });
    await sleep(1200);
    await page.evaluate(() => window.__play.grab(true));
    for (const colour of process.argv.slice(5)) {
      await page.evaluate((c) => { const el = document.getElementById('colour'); el.value = c; el.dispatchEvent(new Event('input')); const nm = document.getElementById('name'); nm.value = 'glow'; nm.dispatchEvent(new Event('change')); }, colour);
      await sleep(1500);
      const f = path.join(outDir, `glow-${colour.slice(1)}.png`);
      await page.screenshot({ path: f });
      console.log(`GLOW ${colour}: told ${await page.evaluate(() => window.__colours().told[window.__play.you()])}`);
    }
  }
  if (what === 'paths') {
    // paths <port> <out dir> [label]: the sword lit; mouse paths drawn as a mouse gives them
    // (D-90; `drawPath`): a circle, a figure-eight, a quick flick, a slow sweep, and a big and a
    // smaller circle looking up (the helicopter), each by a hand and then smooth. Every frame's look, the
    // blade's tip as drawn and as the server last told it, the swing, and the path as drawn,
    // saved as JSON.
    const label = process.argv[5] || 'paths';
    await page.evaluate(() => { window.__play.slot(2); window.__play.setYaw(0); window.__play.look(0); });
    await sleep(1500);
    await page.evaluate(() => window.__play.grab(true));
    await sleep(1500);
    const runs = {};
    for (const real of [true, false]) {
      for (const name of ['circle', 'eight', 'flick', 'sweep', 'heli', 'helismall']) {
        await page.evaluate((b) => { window.__play.setYaw(0); window.__play.look(b); }, name.startsWith('heli') ? HELI_LOOK : 0);
        await sleep(900);
        runs[(real ? '' : 'smooth-') + name] = await page.evaluate(drawPath, [name, real]);
        await sleep(300);
      }
    }
    fs.writeFileSync(path.join(outDir, `${label}.json`), JSON.stringify(runs));
    console.log(`PATHS ${label}: frames`, Object.fromEntries(Object.entries(runs).map(([k, v]) => [k, v.rec.length])));
  }
  if (what === 'film') {
    // film <port> <out dir> <paths json> <label> <run> <from> <to> [observer pitch]: pictures of
    // the blade along a recorded path (`paths`): the swing and the look of 12 frames from `from`
    // to `to` held in turn (`__swingHold`), from your own view; with an observer pitch, a second
    // page (PLAY_START's second place) facing you, looking up by it, films them too, as the
    // server has your blade
    const [jsonPath, label, runName, fromS, toS, obs] = process.argv.slice(5);
    const rec = JSON.parse(fs.readFileSync(jsonPath, 'utf8'))[runName || 'circle'].rec;
    let pageB = null, browserB = null;
    if (obs) {
      browserB = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
      pageB = await browserB.newPage({ viewport: { width: 1280, height: 720 } });
      await pageB.addInitScript(() => { Object.defineProperty(document, 'pointerLockElement', { get: () => document.getElementById('view') }); });
      await pageB.goto(`http://127.0.0.1:${port}/`);
      await pageB.waitForFunction(() => window.__play && window.__play.snaps() > 10 && window.__play.me() && window.__play.baked, null, { timeout: 180000 });
      await pageB.evaluate(() => { document.getElementById('lock').hidden = true; });
    }
    await page.evaluate(() => { window.__play.slot(2); window.__play.setYaw(0); window.__play.look(0); });
    await sleep(1500);
    await page.evaluate(() => window.__play.grab(true));
    await sleep(1200);
    if (pageB) {
      const [a, b] = [await page.evaluate(() => window.__play.me().feet), await pageB.evaluate(() => window.__play.me().feet)];
      const dx = a[0] - b[0], dz = a[2] - b[2];
      console.log(`FILM you at ${a.map((v) => v.toFixed(2))}, the observer at ${b.map((v) => v.toFixed(2))}`);
      await pageB.evaluate(([y, p]) => { window.__play.setYaw(y); window.__play.look(p); for (const el of document.querySelectorAll('.dev')) el.hidden = true; }, [Math.atan2(-dx, -dz), Number(obs)]);
    }
    await page.evaluate(() => { for (const el of document.querySelectorAll('.dev')) el.hidden = true; });
    const from = Number(fromS), count = 12, last = Math.min(rec.length - 1, Number(toS));
    const shots = [];
    for (let i = 0; i < count; i++) {
      const f = rec[from + Math.round(i * (last - from) / count)];
      await page.evaluate((f) => { window.__swingHold = f.sw; window.__play.setYaw(f.yaw); window.__play.look(f.pitch); }, f);
      await sleep(450);
      const own = path.join(outDir, `${label}-own-${String(i).padStart(2, '0')}.png`);
      await page.screenshot({ path: own });
      const row = { own, sw: f.sw, yaw: f.yaw, pitch: f.pitch };
      if (pageB) { row.other = path.join(outDir, `${label}-other-${String(i).padStart(2, '0')}.png`); await pageB.screenshot({ path: row.other }); }
      shots.push(row);
    }
    await page.evaluate(() => { window.__swingHold = null; });
    fs.writeFileSync(path.join(outDir, `${label}-film.json`), JSON.stringify(shots));
    console.log(`FILM ${label}: ${shots.length} frames`);
    if (browserB) await browserB.close();
  }
  await browser.close();
})();

// The helicopter's look: up 1.25 rad before the big circle is drawn (D-90).
const HELI_LOOK = 1.25;

// One mouse path drawn on the page as a mouse gives it (D-90), run in the page: reports at
// 125 Hz in whole counts (0.0022 rad each, the page's look), summed into one mousemove a frame
// as a browser hands them over; the hand's pace wavering (2 to 9 Hz, about 15 % of itself) and a
// tremor (8 to 12 Hz, about 3.5 mrad) while it moves. With `real` false: no wavering, no tremor,
// 1000 Hz. A path is the look's (left, up) offset in rad over time, as play's `swing` tests have
// them.
function drawPath([name, real]) {
  return new Promise((done) => {
    const K = 0.0022, TAU = 2 * Math.PI;
    const smooth = (x) => { x = Math.min(1, Math.max(0, x)); return x * x * (3 - 2 * x); };
    const P = {
      circle: [3 / 1.2 + 0.4, (t) => (t < 3 / 1.2 ? [0.35 * Math.sin(TAU * 1.2 * t), 0.35 * (1 - Math.cos(TAU * 1.2 * t))] : [0, 0])],
      eight: [3 / 0.8 + 0.4, (t) => (t < 3 / 0.8 ? [0.45 * Math.sin(TAU * 0.8 * t), 0.18 * Math.sin(2 * TAU * 0.8 * t)] : [0, 0])],
      flick: [1.0, (t) => [-0.9 * smooth((t - 0.2) / 0.12), 0]],
      sweep: [3.0, (t) => [-1.2 * smooth((t - 0.2) / 2.0), 0]],
      heli: [3.4, (t) => (t < 3 ? [0.5 * Math.sin(TAU * t), 0.5 * (1 - Math.cos(TAU * t))] : [0, 0])],
      helismall: [3.4, (t) => (t < 3 ? [0.3 * Math.sin(TAU * t), 0.3 * (1 - Math.cos(TAU * t))] : [0, 0])],
    };
    let seed = 3;
    const rnd = () => { seed = (seed + 0x6D2B79F5) >>> 0; let t = seed; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
    const fw = [0, 1, 2, 3, 4, 5].map(() => 2 + 7 * rnd()), pw = fw.map(() => TAU * rnd());
    const ft = [0, 1, 2, 3].map(() => 8 + 4 * rnd()), pt = ft.map(() => [TAU * rnd(), TAU * rnd()]);
    const aw = fw.map((f) => 0.15 / (Math.sqrt(3) * TAU * f)), tremor = 0.0035 / Math.SQRT2;
    const [secs, line] = P[name];
    const hand = (t) => {
      if (!real) return line(t);
      let tw = t;
      for (let i = 0; i < fw.length; i++) tw += aw[i] * Math.sin(TAU * fw[i] * t + pw[i]) * smooth(t / 0.2);
      const b = line(Math.max(tw, 0)), a = line(t), c = line(t + 0.02);
      if (Math.hypot(c[0] - a[0], c[1] - a[1]) < 1e-6) return b;
      let x = 0, y = 0;
      for (let i = 0; i < ft.length; i++) { x += Math.sin(TAU * ft[i] * t + pt[i][0]); y += Math.sin(TAU * ft[i] * t + pt[i][1]); }
      return [b[0] + tremor * x, b[1] + tremor * y];
    };
    const rate = real ? 125 : 1000, sent = [0, 0], drv = [];
    let next = 0;
    window.__swingRec = [];
    const t0 = performance.now();
    const step = () => {
      const t = (performance.now() - t0) / 1000;
      let mx = 0, my = 0;
      while ((next + 0.37) / rate <= t) {
        const h = hand((next + 0.37) / rate);
        const cx = Math.round(h[0] / K - sent[0]), cy = Math.round(h[1] / K - sent[1]);
        sent[0] += cx; sent[1] += cy; mx -= cx; my -= cy; next++;
      }
      if (mx || my) document.dispatchEvent(new MouseEvent('mousemove', { movementX: mx, movementY: my }));
      drv.push({ n: window.__swingRec.length, t, ideal: line(t), sent: [sent[0] * K, sent[1] * K] });
      if (t < secs) requestAnimationFrame(step);
      else { const rec = window.__swingRec; window.__swingRec = null; done({ rec, drv }); }
    };
    requestAnimationFrame(step);
  });
}
