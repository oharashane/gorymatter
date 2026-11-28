// D-184's pictures: the page joins as 'film' (its gm-name), waits for the webs demo's first line in
// the server's log, and films OUTDIR/f*.png with times.txt (for train/runs/carguns/mp4.sh), its
// camera beside the web looking along it at what the scene is about (the server says where each
// half second); STILLS=1 also keeps OUTDIR/still-N.png every few seconds.
//   SCENE=spin|stuck|car|bike|bat node train/runs/webs/film.js PORT OUTDIR SERVERLOG
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, log] = process.argv;
const SCENE = process.env.SCENE || 'stuck';
const SECS = Number(process.env.SECS || { spin: 40, stuck: 18, car: 10, bike: 13, bat: 16 }[SCENE]);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
const num = (s) => s.split(',').map(Number);
const v3 = (m, k) => [Number(m[k]), Number(m[k + 1]), Number(m[k + 2])];
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (e) {} document.cookie = 'gm-name=film; path=/; max-age=86400; SameSite=Lax'; });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; });
  console.log('baked');
  let first = null;
  for (let i = 0; i < 1500 && !first; i++) {
    first = fs.readFileSync(log, 'utf8').match(/webs demo: (spin|stuck|car|bike|bat): .*/);
    if (!first) await sleep(100);
  }
  if (!first) throw new Error('no webs demo');
  console.log(first[0]);
  const at = () => {
    const all = [...fs.readFileSync(log, 'utf8').matchAll(/webs demo: [\d.]+ s: at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)/g)];
    const m = all[all.length - 1];
    return m ? v3(m, 1) : null;
  };
  // (the web's middle and the way into it; the spin scene: the spider and its alley's first place)
  let web, way;
  const w = first[0].match(/web at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) across \(([-\d.]+), ([-\d.]+)\)/);
  if (w) { web = v3(w, 1); way = [Number(w[4]), 0, Number(w[5])]; }
  const s = first[0].match(/from \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) to \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)/);
  if (s) {
    const a = v3(s, 1), b = v3(s, 4);
    web = [(a[0] + b[0]) / 2, 0, (a[2] + b[2]) / 2];
    const across = [b[0] - a[0], 0, b[2] - a[2]], l = Math.hypot(across[0], across[2]) || 1;
    way = [-across[2] / l, 0, across[0] / l];
  }
  if (!web) { const p = first[0].match(/spider at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)/); web = v3(p, 1); way = [0, 0, 1]; }
  const side = [way[2], 0, -way[0]];
  // (where the camera stands from what it looks at: along the way (the far side of the web for the
  // stuck player and the bat, facing back), off to one side, up)
  const back = { spin: -7, stuck: 4.5, car: 11, bike: 6.5, bat: 2.0 }[SCENE];
  const aside = { spin: 2.5, stuck: 1.5, car: 2.6, bike: 1.8, bat: 0.7 }[SCENE];
  const up = { spin: 3.2, stuck: 1.0, car: 1.6, bike: 0.9, bat: 0.5 }[SCENE];
  let off = [way[0] * back + side[0] * aside, up, way[2] * back + side[2] * aside];
  if (process.env.OFF) off = num(process.env.OFF);
  const follow = SCENE === 'car' || SCENE === 'bike';
  let target = SCENE === 'bat' ? [web[0], 0.6, web[2]] : [web[0], 1.3, web[2]];
  const cam = target.slice();
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const t0 = Date.now();
  let n = 0, still = 0, lastStill = -10;
  while (Date.now() - t0 < SECS * 1000) {
    const p = at();
    if (p && follow) target = [web[0] - way[0] * 3, 1.0, web[2] - way[2] * 3];
    if (p && SCENE === 'spin') target = [p[0], 1.2, p[2]];
    if (p && SCENE === 'stuck') target = [p[0], p[1] + 1.1, p[2]];
    if (SCENE === 'bat') { const b = fs.readFileSync(log, 'utf8').match(/a bat let out at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)/); if (b) target = v3(b, 1); }
    for (let k = 0; k < 3; k++) cam[k] += (target[k] - cam[k]) * 0.15;
    const eye = SCENE === 'spin' ? [web[0] + off[0], web[1] + off[1], web[2] + off[2]] : [cam[0] + off[0], cam[1] + off[1], cam[2] + off[2]];
    await page.evaluate((c) => window.__play.cam(c), [eye[0], Math.max(eye[1], 0.6), eye[2], cam[0], cam[1], cam[2]]);
    const f = path.join(out, `f${String(n).padStart(4, '0')}.png`);
    await page.screenshot({ path: f });
    const secs = (Date.now() - t0) / 1000;
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${secs.toFixed(3)}\n`);
    if (process.env.STILLS && secs - lastStill > 3) { fs.copyFileSync(f, path.join(out, `still-${still++}.png`)); lastStill = secs; }
    n++;
  }
  await page.evaluate(() => window.__play.cam(null));
  console.log(JSON.stringify({ frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
