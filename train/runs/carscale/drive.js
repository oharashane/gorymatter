// Carscale's drive-by: the page 'driver' at the wheel of the pry demo's car (PLAY_PRY_DEMO,
// PLAY_PRY_STAY, not rolled; PLAY_PRY_MODEL the car), engine running; a second page 'film' standing
// in the street is the camera (the driver's own page hides what a driver's view hides). First stills
// round the parked car (front.png, side.png, rear.png: its driver through the window), then the
// drive-by: the driver taps the throttle (TAP s by its page's clock), then the hand brake, between frames, so on a loaded
// machine the car still creeps past a camera at the roadside on the driver's side, frame by frame
// (OUTDIR/f*.png, times.txt as the frames' own spacing, FRAME s, for train/runs/carguns/mp4.sh).
//   node train/runs/carscale/drive.js PORT OUTDIR [FRAMES]
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, framesArg] = process.argv;
const FRAMES = Number(framesArg || 36);
const TAP = Number(process.env.TAP || 0.35), FRAME = Number(process.env.FRAME || 0.25);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  // (a browser each: a page in a background tab is not drawn, and its keys go unsent)
  const browsers = [];
  const errs = [];
  const open = async (name, w, h) => {
    const browser = await chromium.launch({ args: ['--use-angle=gl', '--ignore-gpu-blocklist', '--enable-gpu'] });
    browsers.push(browser);
    const page = await browser.newPage({ viewport: { width: w, height: h } });
    await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); } catch (e) { /* none */ } }, name);
    page.on('pageerror', (e) => errs.push(`${name}: ${e.message}`));
    await page.goto(`http://127.0.0.1:${port}/`);
    await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
    await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
    return page;
  };
  const driver = await open('driver', 320, 180);
  const car = () => driver.evaluate(() => { const me = window.__play.players()[0]; if (!me || me.veh == null) return null; const v = window.__play.vehicles()[me.veh]; return v && v.chassis != null ? window.__play.objAt(v.chassis).slice(0, 3) : null; });
  let c = null;
  for (let i = 0; i < 600 && !c; i++) { c = await car(); if (!c) await sleep(100); }
  if (!c) throw new Error('no car');
  const film = await open('film', Number(process.env.W || 854), Number(process.env.H || 480));
  const F = (f, a) => film.evaluate(f, a);
  await sleep(3000);
  c = (await car()) || c;
  // (the car faces +z; its left, the driver's side, +x)
  const stills = {
    front: [[c[0] + 3.2, c[1] + 1.0, c[2] + 6.0], [c[0], c[1] + 0.3, c[2]]],
    side: [[c[0] + 5.6, c[1] + 0.9, c[2] - 4.0], [c[0], c[1] + 0.4, c[2] - 0.3]],
    rear: [[c[0] + 3.4, c[1] + 1.3, c[2] - 6.0], [c[0], c[1] + 0.3, c[2]]],
  };
  for (const [name, [cam, at]] of Object.entries(stills)) {
    await F((v) => window.__play.cam(v), [...cam, ...at]);
    await sleep(900);
    await film.screenshot({ path: path.join(out, `${name}.png`) });
  }
  // the drive-by: the camera at the roadside 10 m ahead, 5 m out on the driver's side
  const cam = [c[0] + 5.0, c[1] + 0.8, c[2] + 10];
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  for (let n = 0; n < FRAMES; n++) {
    // (the throttle a moment, then the hand brake: it creeps on between the slow frames)
    await driver.evaluate((g) => { const k = window.__play.keys; k.add('KeyW'); setTimeout(() => { k.delete('KeyW'); k.add('Space'); setTimeout(() => k.delete('Space'), 700); }, g * 1000); }, TAP);
    await sleep(TAP * 1000 + 900);
    const p = await car();
    if (p) await F((v) => window.__play.cam(v), [...cam, p[0], p[1] + 0.3, p[2]]);
    await sleep(150);
    await film.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${(n * FRAME).toFixed(3)}\n`);
  }
  console.log(`frames ${FRAMES} car from ${JSON.stringify(c)} to ${JSON.stringify(await car())} errors ${JSON.stringify(errs)}`);
  for (const b of browsers) await b.close();
})().catch((e) => { console.error(e); process.exit(1); });
