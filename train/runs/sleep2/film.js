// D-168's additions, the picture: a cybercab dozing at its rank in the empty town, then waking and
// driving up when a player walks into the town.
//   node train/runs/sleep2/film.js PORT OUTDIR
// The server runs with PLAY_START under the bridge's deck at the north-west street's gate, out of the
// town (`scenes.sh`), PLAY_HORDE=-, PLAY_SPIDERS=0. The page joins (gm-name set) and, in the sun,
// films as OUTDIR/f*.png with times.txt (for train/runs/carguns/mp4.sh): the cab at its rank by the
// fountain, asleep, 3 s; the player walking south through the gate into the town, the camera on the
// cab as it wakes and drives off; the camera following it to the kerb beside the player; the player
// turning to it. Prints what it saw.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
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
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); if (window.__play.sunPin) window.__play.sunPin(1); });
  await sleep(1500);
  const P = (f, a) => page.evaluate(f, a);
  // the cab nearest the fountain's rank (-34.3, 187)
  const cabAt = () => P(() => {
    const vs = window.__play.vehicles();
    let best = null;
    vs.forEach((v, i) => {
      if (!v || v.model !== 'cab' || v.chassis == null) return;
      const a = window.__play.objAt(v.chassis);
      if (!a) return;
      const d = Math.hypot(a[0] + 34.3, a[2] - 187);
      if (!best || d < best.d) best = { i, d, at: a };
    });
    return best;
  });
  const me = () => P(() => window.__play.me());
  let c = await cabAt();
  console.log('cab', JSON.stringify(c), 'me', JSON.stringify((await me()).feet));
  if (!c) throw new Error('no cab drawn');
  const i0 = c.i;
  let n = 0;
  const t0 = Date.now();
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const frame = async () => { await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) }); fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`); n++; };
  // the camera on the cab from its left and a little ahead, 9 m off, 3 m up
  const onCab = async (back) => {
    const a = (await P((i) => window.__play.objAt(window.__play.vehicles()[i].chassis), i0));
    const q = { x: a[3], y: a[4], z: a[5], w: a[6] };
    // its forward (+z in its frame) and left (+x)
    const rot = (v) => { const [x, y, z] = v; const ix = q.w * x + q.y * z - q.z * y, iy = q.w * y + q.z * x - q.x * z, iz = q.w * z + q.x * y - q.y * x, iw = -q.x * x - q.y * y - q.z * z; return [ix * q.w + iw * -q.x + iy * -q.z - iz * -q.y, iy * q.w + iw * -q.y + iz * -q.x - ix * -q.z, iz * q.w + iw * -q.z + ix * -q.y - iy * -q.x]; };
    const f = rot([0, 0, 1]), l = rot([1, 0, 0]);
    const d = back ? [-f[0] * 9 + l[0] * 3, 3.2, -f[2] * 9 + l[2] * 3] : [l[0] * 8 + f[0] * 3, 2.6, l[2] * 8 + f[2] * 3];
    await P((cam) => window.__play.cam(cam), [a[0] + d[0], a[1] + d[1], a[2] + d[2], a[0], a[1] + 0.6, a[2]]);
    return a;
  };
  // asleep at its rank, 3 s
  for (let k = 0; k < 30; k++) { await onCab(false); await frame(); await sleep(70); }
  const asleepAt = (await cabAt()).at;
  // the player walks south through the gate into the town; the camera stays on the cab
  await P(() => window.__play.setYaw(0));
  await P(() => window.__play.keys.add('KeyW'));
  let walked = false, moved = null, still = null;
  const walkFrom = Date.now();
  for (let k = 0; k < 1500; k++) {
    const m = await me();
    if (!walked && Date.now() - walkFrom > 4000) { await P(() => window.__play.keys.delete('KeyW')); walked = true; }
    const a = await onCab(true);
    if (moved === null && Math.hypot(a[0] - asleepAt[0], a[2] - asleepAt[2]) > 0.5) moved = (Date.now() - t0) / 1000;
    await frame();
    // stopped at the kerb near the player (within 40 m, still 2 s after it had driven): done
    if (moved !== null && m && Math.hypot(a[0] - m.feet[0], a[2] - m.feet[2]) < 40) {
      if (!still || Math.hypot(a[0] - still.at[0], a[2] - still.at[2]) > 0.05) still = { at: a, t: Date.now() };
      else if (Date.now() - still.t > 2000) break;
    }
  }
  if (!walked) await P(() => window.__play.keys.delete('KeyW'));
  // over the player's shoulder: the cab waiting at the kerb for them
  const a = await P((i) => window.__play.objAt(window.__play.vehicles()[i].chassis), i0);
  const f = (await me()).feet;
  const dx = f[0] - a[0], dz = f[2] - a[2], dl = Math.hypot(dx, dz) || 1;
  await P((cam) => window.__play.cam(cam), [f[0] + dx / dl * 4, f[1] + 3.2, f[2] + dz / dl * 4, a[0], a[1] + 0.4, a[2]]);
  for (let k = 0; k < 30; k++) { await frame(); await sleep(70); }
  await P(() => window.__play.cam(null));
  const m = await me();
  console.log(JSON.stringify({ frames: n, cabMovedAt: moved, cabEnd: a.slice(0, 3), feet: m && m.feet, errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
