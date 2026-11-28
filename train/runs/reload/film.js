// D-195's films: R held to reload. Two headless Chromium pages on a server of this build
// (`scenes.sh`): alpha, the one with the gun, joins first and is filmed in its own first-person view
// (own-*.png); film joins second and films alpha from a camera of its own placed before alpha's
// left shoulder (seen-*.png), what any other player's page draws of alpha.
//   node train/runs/reload/film.js PORT OUTDIR SCENE
// SCENE: rifle-held (three shots, the bolt tapped between, then R held until the magazine is in and
// the bolt run home), rifle-cancel (the same, R let go half way through the change), shotgun (four
// shots, the pump tapped between, then R held: shells fed one at a time, let go half way through
// the fourth). The server runs with PLAY_GUNS (the scene's gun), PLAY_START "alpha;film".
// Frames OUTDIR/own/f*.png and OUTDIR/seen/f*.png with their times.txt (for mp4.sh); prints alpha's
// gun as its page was told it before and after, and the R events the server sent.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, scene] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));
for (const d of ['own', 'seen']) fs.mkdirSync(path.join(out, d), { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const errs = [];
  const open = async (name) => {
    const ctx = await browser.newContext({ viewport: { width: 960, height: 540 } });
    const page = await ctx.newPage();
    await page.addInitScript((n) => {
      try { localStorage.setItem('gm-name', n); } catch (e) { /* none kept */ }
      document.cookie = `gm-name=${n}; path=/; max-age=86400; SameSite=Lax`;
      // (the events the server sends, kept with when they came; the mouse held as if locked)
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
    }, name);
    page.on('pageerror', (e) => errs.push(`${name}: ${e.message}`));
    await page.goto(`http://127.0.0.1:${port}/`);
    await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10 && window.__play.me(), null, { timeout: 600000 });
    await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
    return page;
  };
  const alpha = await open('alpha');
  const film = await open('film');
  const A = (f, a) => alpha.evaluate(f, a);
  const F = (f, a) => film.evaluate(f, a);
  const aid = await A(() => window.__play.you());
  await A(() => window.__play.setView(0, -0.12));
  await sleep(1500);
  const feet = async () => F((id) => { const q = window.__play.players().find((p) => p.id === id); return q && q.feet; }, aid);
  // (the camera before alpha's left shoulder, alpha facing -z: ahead of it, to its left, close,
  // looking at its hands)
  const f0 = await feet();
  await F((c) => window.__play.cam(c), [f0[0] - 0.75, f0[1] + 1.5, f0[2] - 1.05, f0[0] + 0.05, f0[1] + 1.15, f0[2]]);
  const gun = () => A(() => window.__play.gun());
  const mine = (ks, since) => A(([ks, since]) => window.__got.filter((g) => g.t > since && ks.includes(g.e.k) && g.e.by === window.__play.you()).map((g) => ({ k: g.e.k, t: Math.round(g.t - since), mag: g.e.mag, q: g.e.q })), [ks, since]);
  const click = () => A(() => { document.dispatchEvent(new MouseEvent('mousedown', { button: 0 })); document.dispatchEvent(new MouseEvent('mouseup', { button: 0 })); });
  const now = () => A(() => performance.now());
  // frames: alpha's view and the camera's, one after the other
  const n = { own: 0, seen: 0 };
  const t0 = Date.now();
  for (const d of ['own', 'seen']) fs.writeFileSync(path.join(out, d, 'times.txt'), '');
  const frame = async () => {
    for (const [d, page] of [['own', alpha], ['seen', film]]) {
      await page.screenshot({ path: path.join(out, d, `f${String(n[d]).padStart(4, '0')}.png`) });
      fs.appendFileSync(path.join(out, d, 'times.txt'), `${n[d]} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
      n[d]++;
    }
  };
  const filmFor = async (ms) => { const end = Date.now() + ms; while (Date.now() < end) await frame(); };
  const filmUntil = async (test, most) => { const end = Date.now() + most; while (Date.now() < end) { await frame(); if (await test()) return true; } return false; };
  // shots, the action tapped between (the rifle fires only down its scope, D-106)
  const rifle = scene.startsWith('rifle');
  const shots = rifle ? 3 : 4;
  for (let i = 0; i < shots; i++) {
    if (rifle) { await A(() => window.__play.aim(true)); await sleep(700); }
    await click();
    await sleep(350);
    if (rifle) await A(() => window.__play.aim(false));
    await A(() => window.__play.reload()); // (a tap: the bolt or the pump)
    await sleep(1100);
  }
  await A(() => window.__play.setView(0, -0.12));
  await sleep(900);
  const before = await gun();
  console.log('before', JSON.stringify(before));
  await filmFor(700);
  const t = await now();
  await A(() => window.__play.holdR(true));
  if (scene === 'rifle-held') {
    await filmUntil(async () => (await mine(['reloaded'], t)).length > 0, 6000);
    await filmFor(500);
    await A(() => window.__play.holdR(false));
  } else if (scene === 'rifle-cancel') {
    await filmUntil(async () => (await mine(['reload'], t)).length > 0, 2000);
    await filmFor(1250);
    await A(() => window.__play.holdR(false));
  } else {
    await filmUntil(async () => (await mine(['loaded'], t)).length >= 3, 6000);
    await filmFor(270);
    await A(() => window.__play.holdR(false));
  }
  await filmFor(1800);
  const after = await gun();
  console.log('after', JSON.stringify(after));
  console.log('events', JSON.stringify(await mine(['reload', 'reloaded', 'load', 'loaded', 'unreload', 'bolt', 'pump', 'pumped'], t)));
  await alpha.screenshot({ path: path.join(out, 'own-last.png') });
  console.log(JSON.stringify({ frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
