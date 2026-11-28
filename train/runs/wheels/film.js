// D-200's pictures: a wheel knocked off, a bent axle's pull, a wheel fitted by hand.
//   node train/runs/wheels/film.js PORT OUTDIR SCENE
// The server runs with PLAY_WHEEL_DEMO set for the scene (`scenes.sh`): a sedan set down at CAR
// (x,z, facing +z). SCENE:
//   off   a camera CAM_BACK m ahead of its front left wheel along the wall, CAM_OUT to its right and
//         CAM_UP up, looking back at it, as it slides into the wall beside it; frames SECS s.
//   pull  the page gets in by the driver's door (E, E), starts it (E) and holds W with the wheel
//         straight SECS s, a camera behind and over it; first a still of the bent wheel from ahead.
//   fit   the wheel is knocked off; the page walks to it, takes it in the left hand, carries it to
//         the hub and holds E; a second page ('watcher') films the first one's body from outside.
// Every scene writes OUTDIR/f*.png and times.txt (for train/runs/carguns/mp4.sh); the sun pinned up.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, scene] = process.argv;
const SECS = Number(process.env.SECS || 6);
const CAR = (process.env.CAR || '-20,140').split(',').map(Number);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
async function open(browser, name) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); } catch (e) { /* none */ } document.cookie = `gm-name=${n}; path=/; max-age=86400; SameSite=Lax`; }, name);
  page.errs = [];
  page.on('pageerror', (e) => page.errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); if (window.__play.sunPin) window.__play.sunPin(1); });
  return page;
}
(async () => {
  // (the watcher in a browser of its own: a page in the background of the same one is throttled,
  // and its player's input goes stale)
  const launch = () => chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const browser = await launch();
  const page = await open(browser, scene === 'fit' ? 'fixer' : 'wheels');
  const browser2 = scene === 'fit' ? await launch() : null;
  const watcher = browser2 ? await open(browser2, 'watcher') : null;
  const cam = watcher || page;
  const P = (f, a) => page.evaluate(f, a);
  let n = 0;
  const t0 = Date.now();
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const shot = async () => {
    await cam.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    n++;
  };
  const film = async (ms, each) => { const end = Date.now() + ms; while (Date.now() < end) { if (each) await each(); await shot(); } };
  // the demo's sedan (the car nearest CAR) and its wheels' objects, as the page has them
  const car = () => P(([cx, cz]) => {
    let best = null;
    window.__play.vehicles().forEach((v, i) => { if (!v || v.chassis == null || !v.wheels) return; const p = window.__play.objAt(v.chassis); if (!p) return; const d = Math.hypot(p[0] - cx, p[2] - cz); if (!best || d < best.d) best = { d, i, at: p, wheels: v.wheels.map((w) => window.__play.objAt(w)) }; });
    return best;
  }, CAR);
  const lookAt = (pg, at) => pg.evaluate((a) => { const me = window.__play.me(); const e = [me.feet[0], me.feet[1] + 1.62, me.feet[2]]; const d = [a[0] - e[0], a[1] - e[1], a[2] - e[2]]; window.__play.setYaw(Math.atan2(-d[0], -d[2])); window.__play.look(Math.atan2(d[1], Math.hypot(d[0], d[2]))); }, at);
  const key = (code, down) => P(([c, d]) => window.dispatchEvent(new KeyboardEvent(d ? 'keydown' : 'keyup', { code: c })), [code, down]);
  const note = (what) => console.log(`${((Date.now() - t0) / 1000).toFixed(2)} s ${what}`);
  for (let i = 0; i < 100 && !(await car()); i++) await sleep(100);
  if (scene === 'off') {
    const c = await car();
    const w = c.wheels[0];
    const back = Number(process.env.CAM_BACK || 5.5), outR = Number(process.env.CAM_OUT || 1.8), up = Number(process.env.CAM_UP || 1.1);
    const lead = Number(process.env.CAM_LEAD || 1.5);
    // (the car faces +z, its left +x, the wall on its left: the camera ahead of it along the wall,
    // looking back at where its front left wheel will meet it, `lead` m on as it slides forward)
    const camAt = [w[0] - outR, w[1] + up, w[2] + back, w[0] - 0.3, w[1], w[2] + lead];
    await P((x) => window.__play.cam(x), camAt);
    await film(SECS * 1000);
    console.log(JSON.stringify({ off: await P(() => window.__play.wheelsOff()), flats: await P(() => window.__play.flats()) }));
  } else if (scene === 'pull') {
    const c = await car();
    const w = c.wheels[0];
    // a still of the bent wheel from ahead and a little to its side, low
    await P((x) => window.__play.cam(x), [w[0] + 0.8, w[1] + 0.12, w[2] + 1.1, w[0] - 0.15, w[1], w[2]]);
    await sleep(2000);
    await page.screenshot({ path: path.join(out, 'bent-wheel.png') });
    // and both front wheels from ahead, low: the left toed in and leaning in, the right straight
    const w1 = c.wheels[1];
    await P((x) => window.__play.cam(x), [(w[0] + w1[0]) / 2, w[1] + 0.25, w[2] + 3.2, (w[0] + w1[0]) / 2, w[1], w[2]]);
    await sleep(1500);
    await page.screenshot({ path: path.join(out, 'bent-ahead.png') });
    await P(() => window.__play.cam(null));
    // in by the driver's door: the page stands by it (PLAY_START), looks at it
    await lookAt(page, [c.at[0] + 0.9, c.at[1] + 0.3, c.at[2] + 0.2]);
    await sleep(600);
    await P(() => window.__play.press('KeyE'));
    await sleep(3000);
    await lookAt(page, [c.at[0] + 0.9, c.at[1] + 0.3, c.at[2] + 0.2]);
    await P(() => window.__play.press('KeyE'));
    for (let i = 0; i < 80 && (await P(() => window.__play.mode())) !== 1; i++) await sleep(100);
    note(`mode ${await P(() => window.__play.mode())}`);
    await sleep(2500);
    await P(() => window.__play.press('KeyE'));
    await sleep(1500);
    // a chase camera behind and above it (BACK m back, UP m up, a little to its left so the toed
    // front left wheel shows), following where it goes but keeping the way it first faced: the
    // car turns away in the frame as it pulls
    const back = Number(process.env.BACK || 7), up = Number(process.env.UP || 4), left = Number(process.env.LEFT || 1.2);
    const chase = () => P(([b, u, l]) => {
      const me = window.__play.me(); const v = me && window.__play.vehicles()[me.veh]; if (!v) return; const p = window.__play.objAt(v.chassis); if (!p) return;
      const [x, y, z] = p;
      window.__play.cam([x + l, y + u, z - b, x, y + 0.2, z + 2]);
    }, [back, up, left]);
    await key('KeyW', true);
    await film(SECS * 1000, chase);
    await key('KeyW', false);
    await key('KeyS', true); await film(1500, chase); await key('KeyS', false);
  } else if (scene === 'fit') {
    // the watcher's camera: beside the car's left, a little ahead, looking at its front left hub
    const c0 = await car();
    const hub0 = c0.wheels[0];
    const camAt = (process.env.FIT_CAM || '2.4,1.2,2.4,0.5,0.35,-0.1').split(',').map(Number);
    await cam.evaluate((x) => window.__play.cam(x), [hub0[0] + camAt[0], hub0[1] + camAt[1], hub0[2] + camAt[2], hub0[0] + camAt[3], hub0[1] + camAt[4], hub0[2] + camAt[5]]);
    for (let i = 0; i < 100 && !(await P(() => window.__play.wheelsOff().length)); i++) await sleep(100);
    const lw = (await P(() => window.__play.wheelsOff()))[0];
    note(`off: ${JSON.stringify(lw)}`);
    await film(2500);
    const wheelAt = () => P((id) => window.__play.objAt(id), lw.obj);
    const feet = () => P(() => window.__play.me().feet);
    // walk to within `near` of a point, looking toward it
    const walkTo = async (target, near) => {
      await key('KeyW', true);
      const end = Date.now() + 12000;
      while (Date.now() < end) {
        const f = await feet();
        const d = Math.hypot(target[0] - f[0], target[2] - f[2]);
        if (d < near) break;
        await P(([t, f]) => window.__play.setYaw(Math.atan2(-(t[0] - f[0]), -(t[2] - f[2]))), [target, f]);
        await shot();
      }
      await key('KeyW', false);
    };
    let w = await wheelAt();
    note(`the wheel lies at ${JSON.stringify(w)}`);
    // (stopping short: the walk carries on a little after W is let go)
    await walkTo(w, 1.9);
    await film(600);
    w = await wheelAt();
    await lookAt(page, w);
    await film(400);
    const f0 = await feet();
    note(`${Math.hypot(w[0] - f0[0], w[2] - f0[2]).toFixed(2)} m from it, looking ${JSON.stringify(await P(() => window.__play.view()))}`);
    // (the left hand held on it; tried again a little nearer if it took nothing)
    let held = false;
    for (let tries = 0; tries < 3 && !held; tries++) {
      await P(() => window.__play.hold(true));
      await film(900, () => lookAt(page, w));
      const h = await P(() => window.__play.me().held);
      held = h !== 65535 && h != null;
      note(`try ${tries + 1}: held ${JSON.stringify(h)}`);
      if (!held) { await P(() => window.__play.hold(false)); await key('KeyW', true); await film(250); await key('KeyW', false); await film(400); w = await wheelAt(); await lookAt(page, w); }
    }
    const c = await car();
    const hub = c.wheels[0];
    await walkTo([hub[0] + 1.0, hub[1], hub[2]], 0.3);
    await lookAt(page, hub);
    await film(800);
    await key('KeyE', true);
    note('E held');
    await film(5200, () => lookAt(page, hub));
    await key('KeyE', false);
    await P(() => window.__play.hold(false));
    note(`after: flats ${JSON.stringify(await P(() => window.__play.flats()))}`);
    await film(2000);
  }
  console.log(JSON.stringify({ scene, frames: n, errs: page.errs, watcher: watcher ? watcher.errs : null }));
  await browser.close();
  if (browser2) await browser2.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
