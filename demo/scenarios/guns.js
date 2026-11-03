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
// The server: PLAY_START=x,z (where you start), PLAY_GUNS=pistol (what you hold), bound to
// 127.0.0.1. `aim` looks along -z (yaw 0), at the warehouse's north wall (its face at z -186) through the
// yard's north gate (x -50 to -32).
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');

const [,, what, port, outDir, nShots] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));
fs.mkdirSync(outDir, { recursive: true });

(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  page.on('pageerror', (e) => console.log('page error:', e.message));
  // the events the server sends, kept with when they came; and the mouse held as if locked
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
  await page.waitForFunction(() => window.__play && window.__play.snaps() > 10 && window.__play.me(), null, { timeout: 120000 });
  const renderer = await page.evaluate(() => { const c = document.createElement('canvas').getContext('webgl2'); const d = c && c.getExtension('WEBGL_debug_renderer_info'); return d ? c.getParameter(d.UNMASKED_RENDERER_WEBGL) : 'unknown'; });
  console.log(`renderer ${renderer}`);
  await page.evaluate(() => { document.getElementById('lock').hidden = true; });
  await page.waitForFunction(() => window.__play.gun().have, null, { timeout: 20000 });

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
        return { cam: window.__play.camPos(), dot: s };
      });
      if (i === 0) await page.screenshot({ path: path.join(outDir, 'sights.png'), clip: { x: 640 - 90, y: 360 - 60, width: 180, height: 120 } });
      const t = await click();
      let shot = null;
      for (let w = 0; w < 40 && !shot; w++) { await sleep(25); shot = (await mine('shot', t))[0]; }
      if (!shot) { console.log(`round ${i + 1}: no shot came back`); continue; }
      // the dot's line: from the eye through the dot as drawn (the page says where it is, or
      // the pistol's sight as it was drawn before D-65: 6 mm under the eye, 0.637 m out)
      const c = at.cam;
      const u = at.dot ? [at.dot[0] - c[0], at.dot[1] - c[1], at.dot[2] - c[2]] : [0, -0.006, -0.637];
      const k = (shot.to[2] - c[2]) / u[2];
      const p = [c[0] + u[0] * k, c[1] + u[1] * k, c[2] + u[2] * k];
      const up = (shot.to[1] - p[1]) * 100, right = (shot.to[0] - p[0]) * 100;
      const d = c[2] - shot.to[2];
      rows.push({ d, up, right, to: shot.to, eye: c });
      console.log(`round ${i + 1}: ${d.toFixed(2)} m, ${up.toFixed(1)} cm up, ${right.toFixed(1)} cm right of the dot`);
    }
    const mean = (f) => rows.reduce((a, r) => a + f(r), 0) / rows.length;
    const ups = rows.map((r) => r.up), rights = rows.map((r) => r.right);
    let spread = 0;
    for (const a of rows) for (const b of rows) spread = Math.max(spread, Math.hypot(a.up - b.up, a.right - b.right));
    console.log(`AIM ${mean((r) => r.d).toFixed(1)} m: mean ${mean((r) => r.up).toFixed(1)} cm up, ${mean((r) => r.right).toFixed(1)} cm right; up ${Math.min(...ups).toFixed(1)} to ${Math.max(...ups).toFixed(1)}, right ${Math.min(...rights).toFixed(1)} to ${Math.max(...rights).toFixed(1)}; group ${spread.toFixed(1)} cm across (${rows.length} rounds)`);
    fs.writeFileSync(path.join(outDir, 'aim.json'), JSON.stringify(rows, null, 1));
  }
  await browser.close();
})();
