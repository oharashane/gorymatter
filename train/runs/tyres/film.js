// D-165: flat tyres, filmed from the page.
//   node train/runs/tyres/film.js PORT OUTDIR SCENE
// SCENE is one of:
//   shoot  the page stands beside a parked car (PLAY_START), a pistol in hand (PLAY_GUNS=pistol),
//          looks at its front left tyre (WHEEL, the car nearest CAR=x,z), aims down the sights and
//          fires once; frames as fast as it can take them.
//   look   CAM=x,y,z,tx,ty,tz from outside, frames for SECS s (the car sagging, the bay's repair).
//   fix    the page stands beside a flat (PLAY_FLAT_DEMO made it), looks at it and holds E 11 s.
//   drive  the page gets into the car by its door (YAW, PITCH: the look at the door), starts it,
//          and drives W with the wheel straight for SECS s, a chase camera behind and over it.
//   cost   no frames: the frame time with the flats drawn and with them left out (ms, the mean
//          over FRAMES frames each, alternating).
// Every scene writes OUTDIR/f*.png and times.txt (each frame's second from the first) for ffmpeg.
// SUN=1 pins the sun up.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, scene] = process.argv;
const SUN = process.env.SUN === '1', SECS = Number(process.env.SECS || 8);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
(async () => {
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'tyres'); } catch (e) { /* none */ } document.cookie = 'gm-name=tyres; path=/; max-age=86400; SameSite=Lax'; });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate((sun) => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); if (window.__play.sunPin) window.__play.sunPin(sun ? 1 : 0); }, SUN);
  await sleep(2500);
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const t0 = Date.now();
  let n = 0;
  const shot = async () => {
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    n++;
  };
  // the car nearest CAR (x,z) and its wheel WHEEL's object, as the page has them
  const car = (process.env.CAR || '0,0').split(',').map(Number), WHEEL = Number(process.env.WHEEL || 0);
  const target = () => page.evaluate(([cx, cz, w]) => {
    const vs = window.__play.vehicles();
    let best = null;
    vs.forEach((v, i) => { if (!v || v.chassis == null || !v.wheels) return; const p = window.__play.objAt(v.chassis); if (!p) return; const d = Math.hypot(p[0] - cx, p[2] - cz); if (!best || d < best.d) best = { d, i, wheel: v.wheels[w] }; });
    return best ? { veh: best.i, at: window.__play.objAt(best.wheel) } : null;
  }, [car[0], car[1], WHEEL]);
  const lookAt = async (at) => {
    await page.evaluate((a) => { const me = window.__play.me(); const e = [me.feet[0], me.feet[1] + 1.62, me.feet[2]]; const d = [a[0] - e[0], a[1] - e[1], a[2] - e[2]]; window.__play.setYaw(Math.atan2(-d[0], -d[2])); window.__play.look(Math.atan2(d[1], Math.hypot(d[0], d[2]))); }, at);
  };
  if (scene === 'shoot') {
    const t = await target();
    await lookAt(t.at);
    await sleep(600);
    await page.evaluate(() => window.__play.aim(true));
    for (let i = 0; i < 12; i++) await shot();
    // (the tyre's lower half, below its arch, and its outer face: LOW of its radius down)
    const t2 = await target();
    await lookAt([t2.at[0], t2.at[1] - Number(process.env.LOW || 0.15), t2.at[2]]);
    await sleep(300);
    await page.evaluate(() => window.__play.slash());
    const end = Date.now() + 2500;
    while (Date.now() < end) await shot();
    await page.evaluate(() => window.__play.aim(false));
    await sleep(800);
    for (let i = 0; i < 6; i++) await shot();
    console.log(JSON.stringify({ flats: await page.evaluate(() => window.__play.flats()) }));
  } else if (scene === 'look') {
    const c = (process.env.CAM || '0,3,0,0,0,10').split(',').map(Number);
    await page.evaluate((c) => window.__play.cam(c), c);
    // (WAITFLAT: the frames start as a flat shows)
    if (process.env.WAITFLAT) {
      for (let i = 0; i < 2400 && !(await page.evaluate(() => window.__play.flats().length)); i++) await sleep(50);
    }
    const end = Date.now() + SECS * 1000;
    while (Date.now() < end) await shot();
  } else if (scene === 'fix') {
    await sleep(1500);
    const t = await target();
    await lookAt(t.at);
    await sleep(800);
    for (let i = 0; i < 6; i++) await shot();
    await page.keyboard.down('KeyE');
    const end = Date.now() + 11500;
    const ring = [];
    while (Date.now() < end) { await shot(); if (n % 10 === 0) ring.push(await page.evaluate(() => window.__play.tyreHint())); }
    await page.keyboard.up('KeyE');
    for (let i = 0; i < 8; i++) await shot();
    console.log(JSON.stringify({ ring, flats: await page.evaluate(() => window.__play.flats()) }));
  } else if (scene === 'drive') {
    const YAW = Number(process.env.YAW || 0), PITCH = Number(process.env.PITCH || -0.3);
    await page.evaluate(([y, p]) => { window.__play.setYaw(y); window.__play.look(p); }, [YAW, PITCH]);
    await sleep(800);
    await page.evaluate(() => window.__play.press('KeyE'));
    for (let i = 0; i < 50 && (await page.evaluate(() => window.__play.mode())) !== 1; i++) await sleep(100);
    console.log('mode', await page.evaluate(() => window.__play.mode()));
    await sleep(600);
    await page.evaluate(() => window.__play.press('KeyE'));
    await sleep(2000);
    // the chase camera: behind and over the car, looking at it
    const chase = () => page.evaluate(() => {
      const me = window.__play.me(); const v = me && window.__play.vehicles()[me.veh]; if (!v) return; const p = window.__play.objAt(v.chassis); if (!p) return;
      const [x, y, z, qx, qy, qz, qw] = p; const fx = 2 * (qx * qz + qw * qy), fz = 1 - 2 * (qx * qx + qy * qy), m = Math.hypot(fx, fz) || 1;
      const rx = fz / m, rz = -fx / m;
      window.__play.cam([x - fx / m * 6.5 + rx * 2.2, y + 2.6, z - fz / m * 6.5 + rz * 2.2, x, y + 0.2, z]);
    });
    await page.keyboard.down('KeyW');
    const end = Date.now() + SECS * 1000;
    while (Date.now() < end) { await chase(); await shot(); }
    await page.keyboard.up('KeyW');
    await page.keyboard.down('KeyS'); await sleep(1500); await page.keyboard.up('KeyS');
    console.log(JSON.stringify({ flats: await page.evaluate(() => window.__play.flats()) }));
  } else if (scene === 'shootfix') {
    // a parked car shot flat and fixed by hand (D-165 with D-166's resting things): the page
    // stands by its tyre (PLAY_START); stills from outside (CAM) before, flat and fixed, and the
    // page's own frames of the shot and of E held 11 s; WAIT s first, so the parked car rests
    const c = (process.env.CAM || '0,3,0,0,0,10').split(',').map(Number);
    const still = async (name) => { await page.evaluate((c) => window.__play.cam(c), c); await sleep(1200); await page.screenshot({ path: path.join(out, name) }); await page.evaluate(() => window.__play.cam(null)); await sleep(300); };
    await sleep(Number(process.env.WAIT || 6) * 1000);
    const rest = await page.evaluate(() => window.__play.restMode ? window.__play.restMode() : null);
    await still('outside-1-before.png');
    const t = await target();
    const wheelId = await page.evaluate(([cx, cz, w]) => { const vs = window.__play.vehicles(); let best = null; vs.forEach((v) => { if (!v || v.chassis == null || !v.wheels) return; const p = window.__play.objAt(v.chassis); if (!p) return; const d = Math.hypot(p[0] - cx, p[2] - cz); if (!best || d < best.d) best = { d, id: v.wheels[w] }; }); return best ? best.id : null; }, [car[0], car[1], WHEEL]);
    const restingBefore = await page.evaluate((id) => window.__play.resting(id), wheelId);
    await lookAt([t.at[0], t.at[1] - Number(process.env.LOW || 0.1), t.at[2]]);
    await page.evaluate(() => window.__play.aim(true));
    await sleep(600);
    for (let i = 0; i < 4; i++) await shot();
    await page.evaluate(() => window.__play.slash());
    let end = Date.now() + 2000;
    while (Date.now() < end) await shot();
    await page.evaluate(() => window.__play.aim(false));
    const flatNow = await page.evaluate(() => window.__play.flats());
    await sleep(1500);
    await still('outside-2-flat.png');
    await lookAt((await target()).at);
    await sleep(500);
    await page.keyboard.down('KeyE');
    end = Date.now() + 11500;
    while (Date.now() < end) await shot();
    await page.keyboard.up('KeyE');
    for (let i = 0; i < 6; i++) await shot();
    const fixedNow = await page.evaluate(() => window.__play.flats());
    await sleep(2500);
    await still('outside-3-fixed.png');
    console.log(JSON.stringify({ rest, restingBefore, flatNow, fixedNow }));
  } else if (scene === 'cost') {
    // a view of the flats (CAM), then FRAMES frames' time with them drawn and left out in turn
    const c = (process.env.CAM || '0,3,0,0,0,10').split(',').map(Number);
    await page.evaluate((c) => window.__play.cam(c), c);
    await sleep(1500);
    const FR = Number(process.env.FRAMES || 300);
    const res = await page.evaluate(async (FR) => {
      const frame = () => new Promise((r) => requestAnimationFrame(r));
      const times = { on: [], off: [] };
      for (let round = 0; round < 6; round++) {
        const off = round % 2 === 1;
        window.__play.flatsOff(off);
        for (let i = 0; i < 10; i++) await frame();
        for (let i = 0; i < FR / 6; i++) { const a = performance.now(); await frame(); times[off ? 'off' : 'on'].push(performance.now() - a); }
      }
      window.__play.flatsOff(false);
      const mean = (xs) => xs.reduce((a, b) => a + b, 0) / xs.length;
      window.__play.flatCost();
      for (let i = 0; i < FR; i++) await frame();
      return { on: mean(times.on), off: mean(times.off), flats: window.__play.flats(), update: window.__play.flatCost(), meshes: window.__play.flatMeshes() };
    }, FR);
    console.log(JSON.stringify(res));
  }
  console.log(JSON.stringify({ scene, frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
