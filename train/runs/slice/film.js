// The sword's plane's pictures: the page joins as 'film' (its gm-name), waits for the slice demo's
// first line in the server's log (`PLAY_SLICE_DEMO`, slicedemo.rs), sets its camera a metre beside
// the spot the stroke goes through (`FAR`, `BACK`, `LIFT` move it), and films
// OUTDIR/f*.png with times.txt (for train/runs/carguns/mp4.sh); STILLS=1 also keeps
// OUTDIR/still-N.png each second. Prints the page's cut meshes each second (faces in each).
//   node train/runs/slice/film.js PORT OUTDIR SERVERLOG forearm|head|torso|thigh|half
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, log, what] = process.argv;
const SECS = Number(process.env.SECS || 27);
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
  await page.evaluate(() => { document.getElementById('lock').hidden = true; });
  console.log('baked');
  const P = (f, a) => page.evaluate(f, a);
  const pat = /slice demo: (\w+): swordsman at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) facing \(([-\d.]+), ([-\d.]+)\); zombie at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\); spot \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)/;
  let m = null;
  for (let i = 0; i < 1200 && !m; i++) {
    m = fs.readFileSync(log, 'utf8').match(pat);
    if (!m) await sleep(100);
  }
  if (!m) throw new Error('no slice demo line');
  const n = (i) => Number(m[i]);
  const way = [n(5), 0, n(6)], z = [n(7), n(8), n(9)], spot = [n(10), n(11), n(12)];
  // beside the spot the stroke goes through, on its side of the zombie (the swordsman's right is
  // look × up), square across from it (BACK > 0 toward the swordsman), a little above it, looking at it
  const right = [-way[2], 0, way[0]];
  const off = (spot[0] - z[0]) * right[0] + (spot[2] - z[2]) * right[2];
  const side = Math.abs(off) < 0.05 ? 1 : Math.sign(off);
  const far = Number(process.env.FAR || 1.4), back = Number(process.env.BACK || 0), lift = Number(process.env.LIFT || 0.1);
  const cam = [spot[0] + right[0] * far * side - way[0] * back, spot[1] + lift, spot[2] + right[2] * far * side - way[2] * back, spot[0], spot[1] - 0.05, spot[2]];
  // (the camera follows the server's latest line: a metre beside the spot it aims at, or, after a
  // stroke, close over the piece it cut off as it lies, looking down at its cut face)
  const camAt = (sp) => [sp[0] + right[0] * far * side - way[0] * back, sp[1] + lift, sp[2] + right[2] * far * side - way[2] * back, sp[0], sp[1] - 0.05, sp[2], 0, 1, 0, FOV];
  const near = Number(process.env.NEAR || 1.0), FOV = Number(process.env.FOV || 32);
  // (a piece: from above it, a little out the way its cut face looks across the ground, so the
  // camera never goes under the floor or into the body lying beside it)
  const camPiece = (sp, f) => {
    let h = Math.hypot(f[0], f[2]);
    const u = h > 0.2 ? [f[0] / h, f[2] / h] : [right[0] * side, right[2] * side];
    return [sp[0] + u[0] * near * 0.4, sp[1] + near * 1.05, sp[2] + u[1] * near * 0.4, sp[0], sp[1], sp[2], 0, 1, 0, FOV];
  };
  // (a top half crawling at the swordsman: from its side 2.8 m off, over it, the swordsman in
  // the frame ahead of it; the camera held still once set, so the crawl reads against the ground)
  let halfCam = null;
  const camHalf = (sp) => {
    if (!halfCam) {
      const t = [sp[0] - way[0] * 0.9, sp[1], sp[2] - way[2] * 0.9];
      halfCam = [t[0] + right[0] * 2.8, t[1] + 1.4, t[2] + right[2] * 2.8, t[0], t[1] + 0.1, t[2], 0, 1, 0, 50];
    }
    return halfCam;
  };
  let lastLine = '';
  const follow = async () => {
    const all = [...fs.readFileSync(log, 'utf8').matchAll(/slice demo: (aim spot|piece at|half at) \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)(?: facing \(([-\d.]+), ([-\d.]+), ([-\d.]+)\))?/g)];
    const a = all.length ? all[all.length - 1] : null;
    if (!a || (a[0] === lastLine && all.length === follow.n)) return;
    follow.n = all.length; lastLine = a[0];
    const sp = [Number(a[2]), Number(a[3]), Number(a[4])];
    await P((c) => window.__play.cam(c), a[1] === 'half at' ? camHalf(sp) : a[1] === 'piece at' ? camPiece(sp, [Number(a[5]), Number(a[6]), Number(a[7])]) : camAt(sp));
  };
  await P((c) => window.__play.cam(c), cam);
  await sleep(Number(process.env.WAIT || 0) * 1000);
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const t0 = Date.now();
  let k = 0, said = -1;
  while (Date.now() - t0 < SECS * 1000) {
    await follow();
    const f = path.join(out, `f${String(k).padStart(4, '0')}.png`);
    await page.screenshot({ path: f });
    const t = (Date.now() - t0) / 1000;
    fs.appendFileSync(path.join(out, 'times.txt'), `${k} ${t.toFixed(3)}\n`);
    k++;
    if (Math.floor(t) !== said) {
      said = Math.floor(t);
      if (process.env.STILLS) fs.copyFileSync(f, path.join(out, `still-${said}.png`));
      const c = await P(() => window.__play.cuts());
      console.log(`${said} s: ${c.length} cut meshes on the page (faces ${c.join(', ')})`);
    }
  }
  await P(() => window.__play.cam(null));
  console.log(JSON.stringify({ frames: k, errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
