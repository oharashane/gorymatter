// D-181's pictures: the bats at dusk pouring out from under the bridge, round a lamp at night, out
// of a car whose door opens (`PLAY_BATS_DEMO`, bats.rs).
//   node train/runs/bats/film.js PORT OUTDIR SERVERLOG dusk|lamps|car
// The page joins as 'film', waits for the demo's line in the server's log, sets the camera on it
// and films OUTDIR/f*.png with times.txt (for train/runs/carguns/mp4.sh). Prints the bats drawn
// each second (flying, their wings open, dead).
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, log, what] = process.argv;
const SECS = Number(process.env.SECS || 12);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
const num = (m, i) => Number(m[i]);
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
  const pats = {
    dusk: /bats demo: dusk, the sun sets in 5 s; the colony at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) comes in by \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)/,
    lamps: /bats demo: lamps, every flock to the lamp at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\), open toward \(([-\d.]+), ([-\d.]+)\)/,
    burst: /bats demo: burst in 4 s, the colony at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) comes in by \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)/,
    car: /bats demo: car, the \w+ at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) facing \(([-\d.]+), ([-\d.]+)\), its door at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)/,
  };
  let m = null;
  for (let i = 0; i < 1200 && !m; i++) {
    m = fs.readFileSync(log, 'utf8').match(pats[what]);
    if (!m) await sleep(100);
  }
  if (!m) throw new Error('no bats demo line');
  let cam;
  if (what === 'dusk') {
    // under the deck behind the colony, low, looking up and out past the deck's edge at the
    // twilight sky: they pour out against it, in silhouette
    const at = [num(m, 1), num(m, 2), num(m, 3)], come = [num(m, 4), num(m, 5), num(m, 6)];
    const out = [come[0] - at[0], 0, come[2] - at[2]], l = Math.hypot(out[0], out[2]) || 1;
    const o = [out[0] / l, out[2] / l];
    const back = Number(process.env.FAR || 4);
    cam = [at[0] - o[0] * back, 1.4, at[2] - o[1] * back, at[0] + o[0] * 12, at[1] + 4.0, at[2] + o[1] * 12];
  } else if (what === 'burst') {
    // from along the deck to the west and out over the street, looking between the colony under the
    // deck and the zombies standing south of it (`PLAY_HORDE_AT` 3 m east of it and 24 m out), low,
    // looking up a little
    const at = [num(m, 1), num(m, 2), num(m, 3)];
    cam = [at[0] - 12, 1.6, at[2] - 14, at[0] + 7.7, 4.0, at[2] - 10.6];
  } else if (what === 'lamps') {
    // (out along the way most open from it, a little up, looking back at it)
    const l = [num(m, 1), num(m, 2), num(m, 3)], w = [num(m, 4), num(m, 5)];
    const far = Number(process.env.FAR || 12);
    cam = [l[0] + w[0] * far, 2.5, l[2] + w[1] * far, l[0], l[1] - 0.5, l[2]];
  } else {
    const car = [num(m, 1), num(m, 2), num(m, 3)], fwd = [num(m, 4), 0, num(m, 5)], door = [num(m, 6), num(m, 7), num(m, 8)];
    const side = [door[0] - car[0], 0, door[2] - car[2]], l = Math.hypot(side[0], side[2]) || 1;
    const far = Number(process.env.FAR || 6);
    cam = [door[0] + side[0] / l * far + fwd[0] * 3, 1.7, door[2] + side[2] / l * far + fwd[2] * 3, door[0], door[1] + 0.6, door[2]];
  }
  await P((c) => window.__play.cam(c), cam);
  // (`WAIT` s more before filming: the flocks on their way to the lamp)
  await sleep(Number(process.env.WAIT || 0) * 1000);
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const t0 = Date.now();
  let n = 0, said = -1;
  while (Date.now() - t0 < SECS * 1000) {
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    const t = (Date.now() - t0) / 1000;
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${t.toFixed(3)}\n`);
    n++;
    if (Math.floor(t) !== said) {
      said = Math.floor(t);
      const b = await P(() => window.__play.bats());
      const fly = b.filter((x) => x.speed > 1.2 && !x.dead);
      console.log(`${said} s: ${b.length} bats drawn, ${fly.length} flying, ${b.filter((x) => x.dead).length} dead`);
    }
  }
  await P(() => window.__play.cam(null));
  console.log(JSON.stringify({ frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
