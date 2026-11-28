// D-188's pictures: the page joins as 'film' (its gm-name), waits for fire's demo to say where its
// scene is in the server's log, and films OUTDIR/f*.png with times.txt (for
// train/runs/carguns/mp4.sh) from a camera beside the fire looking at it; after the first REAL
// seconds a time-lapse: a frame every GAP s, played LAPSE times as fast (the times say so). Stills
// at the moments given (STILLS, seconds of the scene, comma-separated).
//   SCENE=alley|zombie|car|crash|rearend|cyber|petrol|wind node train/runs/fire/film.js PORT OUTDIR SERVERLOG
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, log] = process.argv;
const SCENE = process.env.SCENE || 'alley';
const SECS = Number(process.env.SECS || { alley: 900, zombie: 75, car: 720, crash: 300, rearend: 300, cyber: 300, petrol: 150, wind: 30 }[SCENE]);
const REAL = Number(process.env.REAL || { alley: 25, zombie: 75, car: 25, crash: 30, rearend: 30, cyber: 100, petrol: 60, wind: 30 }[SCENE]);
const GAP = Number(process.env.GAP || 2);
const LAPSE = Number(process.env.LAPSE || { alley: 30, zombie: 1, car: 24, crash: 12, rearend: 12, cyber: 10, petrol: 6, wind: 1 }[SCENE]);
const STILLS = (process.env.STILLS || { alley: '3,60,240,480,860', zombie: '3,15,40,60,72', car: '3,60,200,400,700', crash: '1,4,10,30,120,280', rearend: '1,4,10,30,120,280', cyber: '5,35,60,75,95,200', petrol: '5,18,24,28,32,40,60,100', wind: '1,3,5,8,12,20' }[SCENE]).split(',').map(Number);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
const v3 = (m, k) => [Number(m[k]), Number(m[k + 1]), Number(m[k + 2])];
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (e) {} document.cookie = 'gm-name=film; path=/; max-age=86400; SameSite=Lax'; });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; for (const e of document.querySelectorAll('.dev')) e.style.display = 'none'; });
  console.log('baked');
  let first = null;
  for (let i = 0; i < 3000 && !first; i++) {
    first = fs.readFileSync(log, 'utf8').match(/fire demo: (alley|zombie|car|crash|rearend|cyber|petrol|wind): .*/);
    if (!first) await sleep(100);
  }
  if (!first) throw new Error('no fire demo');
  console.log(first[0]);
  const at = () => {
    const all = [...fs.readFileSync(log, 'utf8').matchAll(/fire demo: [\d.]+ s: at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)/g)];
    const m = all[all.length - 1];
    return m ? v3(m, 1) : null;
  };
  let target, eye;
  if (SCENE === 'alley') {
    const m = first[0].match(/stack at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) along \(([-\d.]+), ([-\d.]+)\)/);
    const base = v3(m, 1), a = [Number(m[4]), 0, Number(m[5])], side = [a[2], 0, -a[0]];
    target = [base[0], base[1] + 1.6, base[2]];
    // (from down the alley, a little to one side and up: the stack, the pallet and the carton in view)
    eye = [base[0] - a[0] * 12 + side[0] * 1.2, base[1] + 3.0, base[2] - a[2] * 12 + side[2] * 1.2];
  } else if (SCENE === 'crash') {
    const m = first[0].match(/player at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) going .* at \(([-\d.]+), ([-\d.]+)\)/);
    const me = v3(m, 1), wall = [Number(m[4]), me[1], Number(m[5])];
    const d = [wall[0] - me[0], 0, wall[2] - me[2]], l = Math.hypot(d[0], d[2]) || 1, side = [d[2] / l, 0, -d[0] / l];
    // (off to one side of the car's way, two thirds of the way to the wall: its run and the wall in view)
    target = [wall[0] - d[0] / l * 3, me[1] + 0.8, wall[2] - d[2] / l * 3];
    eye = [me[0] + d[0] * 0.6 + side[0] * 9, me[1] + 3.5, me[2] + d[2] * 0.6 + side[2] * 9];
  } else if (SCENE === 'rearend') {
    // (to one side of the two cars, level with the hatchback's tail)
    const m = first[0].match(/hatch at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) player at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)/);
    const p = v3(m, 1), me = v3(m, 4);
    const d = [p[0] - me[0], 0, p[2] - me[2]], l = Math.hypot(d[0], d[2]) || 1, side = [d[2] / l, 0, -d[0] / l];
    target = [p[0] - d[0] / l * 2.5, p[1] + 0.6, p[2] - d[2] / l * 2.5];
    eye = [p[0] - d[0] / l * 9 + side[0] * 7, p[1] + 4.0, p[2] - d[2] / l * 9 + side[2] * 7];
  } else if (SCENE === 'wind') {
    // (the player runs down the ramp: W, then W again held, the page's run, D-190)
    const m = first[0].match(/player at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) yaw ([-\d.]+)/);
    const me = v3(m, 1);
    await page.evaluate((y) => { window.__play.setYaw(y); window.__play.look(0); }, Number(m[4]));
    await page.keyboard.down('KeyW'); await sleep(60); await page.keyboard.up('KeyW'); await sleep(80); await page.keyboard.down('KeyW');
    target = [me[0], me[1] + 1.0, me[2]];
    eye = [me[0] - 4, me[1] + 2.5, me[2] - 6];
  } else {
    const m = first[0].match(/at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) player at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)/);
    const p = v3(m, 1), me = v3(m, 4);
    const d = [p[0] - me[0], 0, p[2] - me[2]], l = Math.hypot(d[0], d[2]) || 1, side = [d[2] / l, 0, -d[0] / l];
    target = [p[0], p[1] + 1.0, p[2]];
    const back = SCENE === 'car' ? 8 : SCENE === 'petrol' ? Number(process.env.BACK || 2) : 5, aside = SCENE === 'car' ? 4 : SCENE === 'petrol' ? Number(process.env.ASIDE || -5) : 3;
    eye = [p[0] - d[0] / l * back + side[0] * aside, p[1] + (SCENE === 'car' ? 3.0 : 2.2), p[2] - d[2] / l * back + side[2] * aside];
    // (the petrol car's bonnet and the smoke off it, from its side, D-188's fourth addition)
    if (SCENE === 'petrol') target = [p[0] + d[0] / l * 1.5, p[1] + 1.0, p[2] + d[2] / l * 1.5];
  }
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const t0 = Date.now();
  let n = 0, shown = 0, stillK = 0;
  const cam = target.slice();
  while (Date.now() - t0 < SECS * 1000) {
    const secs = (Date.now() - t0) / 1000;
    if (SCENE === 'wind') {
      const p = at();
      if (p) { for (let k = 0; k < 3; k++) cam[k] += ([p[0], p[1] + 1.0, p[2]][k] - cam[k]) * 0.5; eye = [cam[0] - 4, cam[1] + 1.5, cam[2] - 6]; target = cam.slice(); }
    }
    if (SCENE === 'rearend' || SCENE === 'crash' || SCENE === 'cyber') {
      // (looking at the struck car where it is, the camera where it stood)
      const p = at();
      if (p) { const t = [p[0], p[1] + 0.6, p[2]]; for (let k = 0; k < 3; k++) target[k] += (t[k] - target[k]) * 0.3; }
    }
    if (SCENE === 'zombie') {
      const p = at();
      if (p) { for (let k = 0; k < 3; k++) cam[k] += ([p[0], p[1] + 0.4, p[2]][k] - cam[k]) * 0.2; eye = [cam[0] - 4.5, cam[1] + 1.8, cam[2] - 4.5]; }
    }
    await page.evaluate((c) => window.__play.cam(c), [eye[0], eye[1], eye[2], SCENE === 'zombie' ? cam[0] : target[0], SCENE === 'zombie' ? cam[1] : target[1], SCENE === 'zombie' ? cam[2] : target[2]]);
    const f = path.join(out, `f${String(n).padStart(4, '0')}.png`);
    await page.screenshot({ path: f });
    // (the time it plays at: real for the first REAL s, then LAPSE times as fast)
    shown = secs <= REAL ? secs : REAL + (secs - REAL) / LAPSE;
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${shown.toFixed(3)}\n`);
    while (stillK < STILLS.length && secs >= STILLS[stillK]) { fs.copyFileSync(f, path.join(out, `still-${Math.round(STILLS[stillK])}s.png`)); stillK++; }
    n++;
    if (secs > REAL) await sleep(GAP * 1000 - 150);
  }
  await page.evaluate(() => window.__play.cam(null));
  console.log(JSON.stringify({ frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
