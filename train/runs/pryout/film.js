// D-196's pictures, first person: stuck in a rolled sedan, and each way out.
//   node train/runs/pryout/film.js PORT OUTDIR SCENE
// SCENE: rollover (the roll, then E: stuck, a strain, a look about), windscreen (taps of the wand
// break it, E crawls out through it), door (taps on the jammed door spring its latch and take it off
// its hinges, E crawls out), roof (the grab on the roof tears its seam and folds it back, E climbs
// out), roofout (the same filmed by a second page, 'spectator', standing by the car), nowand (stuck
// without a wand: a minute on the wreck catches fire), respawn (stuck without a wand, the pause screen's
// Respawn). The server runs with PLAY_PRY_DEMO (`scenes.sh`): two seconds after the page joins it puts
// the page's player at the wheel of a sedan, rolls it, and tries the doors. The page joins as 'film'
// and films its own eye as OUTDIR/f*.png with times.txt (for mp4.sh).
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, scene] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (e) {} });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
  // (roofout: a second page standing by films the car; the first, in it, does as in roof)
  let cam = null;
  if (scene === 'roofout' || scene === 'burn' || scene === 'fistsout') {
    cam = await browser.newPage({ viewport: { width: 1280, height: 720 } });
    await cam.addInitScript(() => { try { localStorage.setItem('gm-name', 'spectator'); } catch (e) {} });
    cam.on('pageerror', (e) => errs.push('cam: ' + e.message));
  }
  const P = (f, a) => page.evaluate(f, a);
  const me = () => P(() => { const m = window.__play.me(); return m && { feet: m.feet, mode: m.mode, tool: m.tool, veh: m.veh }; });
  let n = 0;
  const t0 = Date.now();
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const frame = async () => {
    await (cam || page).screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    n++;
  };
  const film = async (ms, each) => { const end = Date.now() + ms; while (Date.now() < end) { if (each) await each(); await frame(); } };
  const note = async (what) => { const m = await me(); console.log(`${((Date.now() - t0) / 1000).toFixed(2)} s ${what}: ${JSON.stringify(m)}`); };
  // a point of the car you sit in, from its frame (x to its left, y up, z ahead)
  const carPoint = (local) => P((l) => { const me = window.__play.me(); const v = window.__play.vehicles()[me.veh]; if (!v) return null; const o = window.__play.objAt(v.chassis); if (!o) return null; const [x, y, z, qx, qy, qz, qw] = o; const cr = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]; const u = [qx, qy, qz]; const t = cr(u, l).map((c) => 2 * c); const c2 = cr(u, t); return [x + l[0] + qw * t[0] + c2[0], y + l[1] + qw * t[1] + c2[1], z + l[2] + qw * t[2] + c2[2]]; }, local);
  const look = async (local) => { const p = await carPoint(local); if (p) await P((q) => window.__play.seatLook(q), p); return p; };
  const stuck = () => P(() => window.__play.stuck().includes(window.__play.you()));
  // the demo: in the seat, rolled, the doors tried
  await P(() => window.__play.setView(0, -0.1));
  for (let i = 0; i < 400; i++) { const m = await me(); if (m && m.mode === 1) break; await sleep(50); }
  await note('at the wheel');
  if (scene === 'rollover') {
    await film(9000);
    // (the getting out tries both doors along its path, D-193, before it says so)
    for (let i = 0; i < 120 && !(await stuck()); i++) await frame();
  } else {
    for (let i = 0; i < 300; i++) { if (await stuck()) break; await sleep(50); }
  }
  if (cam) {
    await cam.goto(`http://127.0.0.1:${port}/`);
    await cam.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
    await cam.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
    // (stood off the car's roof side, looking at the roof)
    await sleep(1500);
    // (fistsout: walked over before the car's windscreen, a few metres off)
    if (scene === 'fistsout') {
      const k = (c, d) => cam.evaluate(([c, d]) => window.dispatchEvent(new KeyboardEvent(d ? 'keydown' : 'keyup', { code: c })), [c, d]);
      const p = await carPoint([0, 0.3, 4.2]);
      if (p) await cam.evaluate((q) => window.__play.lookAt([q[0], q[1] + 1.3, q[2]]), p);
      for (let i = 0; i < 40; i++) {
        const me = await cam.evaluate(() => window.__play.me().feet);
        if (!p || Math.hypot(me[0] - p[0], me[2] - p[2]) < 0.8) break;
        await cam.evaluate((q) => window.__play.lookAt([q[0], q[1] + 1.3, q[2]]), p);
        await k('KeyW', true); await sleep(120); await k('KeyW', false);
      }
    }
  }
  const camLook = async () => { if (!cam) return; const p = await carPoint(scene === 'burn' ? [0, 0.3, 1.2] : scene === 'fistsout' ? [0.2, 0.5, 0.5] : [0, 0.8, 0]); if (p) await cam.evaluate((q) => window.__play.lookAt(q), p); };
  await note(await stuck() ? 'stuck' : 'not stuck');
  // (the higher of the two doors: the one not on the ground)
  const doors = { l: [0.83, 0.07, 0.4], r: [-0.83, 0.07, 0.4] };
  const lp = await carPoint(doors.l), rp = await carPoint(doors.r);
  const upDoor = lp && rp && lp[1] > rp[1] ? [0.8, 0.1, 0.35] : [-0.8, 0.1, 0.35];
  if (scene === 'rollover') {
    await P(() => window.__play.press('KeyE'));
    await film(1500);
    await note('E: still stuck');
    for (const at of [[0, 0.5, 2], upDoor, [0, 0.9, -0.2], [0, 0.5, 2]]) { await look(at); await film(900); }
  } else if (scene === 'windscreen') {
    for (let i = 0; i < 10; i++) {
      await look([0.2, 0.55, 0.75]);
      await film(250);
      await P(() => window.__play.click());
      await film(450);
    }
    await note('tapped');
    await film(600);
    await P(() => window.__play.press('KeyE'));
    await note('E: out through the windscreen');
    await film(3500);
  } else if (scene === 'door') {
    for (let i = 0; i < 7; i++) {
      await look(upDoor);
      await film(250);
      await P(() => window.__play.click());
      await film(600);
    }
    await note('tapped');
    await film(600);
    await P(() => window.__play.press('KeyE'));
    await note('E: out through the doorway');
    await film(3500);
  } else if (scene === 'roof' || scene === 'roofout') {
    await camLook();
    await look([0, 0.8, 0.55]);
    await film(500);
    await P(() => window.__play.grab(true));
    await film(400);
    await note('took the roof');
    const end = Date.now() + 6000;
    await film(6000, async () => { const k = 1 - (end - Date.now()) / 6000; await look([0, 1.2 + 1.4 * k, 0.4 - 1.2 * k]); await camLook(); });
    await P(() => window.__play.grab(false));
    await note('let go');
    await film(600);
    await P(() => window.__play.press('KeyE'));
    await note('E: out over the roof');
    await film(3500, camLook);
  } else if (scene === 'nowand') {
    // a look about, free in the seat; then the minute's wait (not filmed) and the fire
    for (const at of [[0, 0.5, 2], upDoor, [0, 0.9, -0.2]]) { await look(at); await film(900); }
    await note('stuck without a wand');
    await sleep(48000);
    await note('a minute stuck');
    await look([0, 0.4, 2.2]);
    await film(20000, () => look([0, 0.4, 2.2]));
  } else if (scene === 'fists' || scene === 'fistsout') {
    // stuck without a wand: the bare hands (1), each button its own, jabbing the window over you in
    // turn until it breaks; then E crawls out through it (D-196's round two); fistsout: the
    // windscreen, filmed by a second player standing before the car's nose
    await P(() => window.__play.slot(1));
    const win = scene === 'fistsout' ? [0.25, 0.55, 0.75] : upDoor[0] > 0 ? [0.78, 0.55, 0.4] : [-0.78, 0.55, 0.4];
    await camLook();
    // (a punch every half second, left and right in turn: the window over you is tempered and gives at
    // the third, the windscreen laminated and gives at the fifth, D-196's round three)
    let n = 0;
    const punches = scene === 'fistsout' ? 7 : 5;
    await film(800, async () => { await look(win); await camLook(); });
    for (; n < punches; n++) {
      await look(win);
      if (n % 2 === 0) await P(() => window.__play.click()); else await P(() => window.__play.rclick());
      await film(550, async () => { await look(win); await camLook(); });
    }
    await note(`jabbed ${n} times`);
    await film(500);
    await P(() => window.__play.press('KeyE'));
    await note('E: out through the window');
    await film(3500, camLook);
  } else if (scene === 'burn') {
    // stuck (with your wand or not, it burns): seen from outside by a second player standing by,
    // from the smoke to its catching at the minute
    await camLook();
    await film(3000, camLook);
    await note('stuck: the minute starts');
    await sleep(38000);
    await note('the smoke soon');
    await film(24000, camLook);
  } else if (scene === 'respawn') {
    await look([0, 0.5, 2]);
    await film(1500);
    await page.evaluate(() => { document.getElementById('lock').hidden = false; });
    await film(1200);
    await page.click('#respawn');
    await note('Respawn pressed');
    await film(600);
    await page.evaluate(() => { document.getElementById('lock').hidden = true; });
    await film(9000);
  }
  // out: turned to look back at the car
  if (['windscreen', 'door', 'roof', 'fists'].includes(scene)) {
    const car = await P(() => { const me = window.__play.me(); let best = null; for (const v of Object.values(window.__play.vehicles())) { if (!v || v.chassis == null) continue; const o = window.__play.objAt(v.chassis); if (!o) continue; const d = Math.hypot(o[0] - me.feet[0], o[2] - me.feet[2]); if (!best || d < best.d) best = { d, o }; } return best && best.o; });
    if (car) { await P((c) => window.__play.lookAt([c[0], c[1] + 0.3, c[2]]), car); await film(2500); }
  }
  await note('end');
  if (errs.length) console.log('page errors:', errs.slice(0, 5));
  await browser.close();
})();
