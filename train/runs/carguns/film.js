// D-163 (after D-158's): a car with mounted guns at work, filmed from a camera that follows it, or with
// CAM=eyes from the page's own player's eyes (in the turret's seat: PLAY_KIT_GUNNER); and the page's
// time a frame (the median of `__frameMs`) before the guns fire (0.6 to QUIET s) and while they do
// (FIRE_FROM s to the end), written to OUTDIR/frames.json.
//   node train/runs/carguns/film.js PORT OUTDIR
// The server runs with PLAY_KIT_DEMO=kits@model,AT,AGAIN (and PLAY_HORDE=-, PLAY_SPIDERS=0); AT and
// AGAIN here are the same seconds. MODEL is the demo car's model (the newest vehicle of it is
// followed); CAM is the eye against the car (x its left, y up, z its nose, m) and LOOK the point it
// looks at against the car; SUN=1 pins the sun up; END the seconds filmed (12 unless given);
// MENU=1 instead opens the station's menu over the car on the pad and takes one still (OUTDIR/menu.png).
// Frames go to OUTDIR/f*.png with times.txt (each frame's second after the round began).
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const AT = Number(process.env.AT), AGAIN = Number(process.env.AGAIN || 0);
const MODEL = process.env.MODEL || 'sedan';
const CAM = (process.env.CAM || '-5,2.2,-6').split(',').map(Number);
const LOOK = (process.env.LOOK || '0,0.6,2').split(',').map(Number);
const SUN = process.env.SUN === '1';
const END = Number(process.env.END || 12);
(async () => {
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  const errs = [];
  page.on('pageerror', (e) => { errs.push(e.message); console.log('page error:', e.message); });
  // (a name before the page loads: since names2 the page joins only with one)
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (e) {} });
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 900000 });
  await page.evaluate((sun) => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(sun ? 1 : 0); }, SUN);
  const serverS = () => page.evaluate(() => window.__play.serverT());
  const until = async (s) => { while ((await serverS()) < s) await sleep(40); };
  const now = await serverS();
  const k = AGAIN > 0 ? Math.max(0, Math.ceil((now + 2 - AT) / AGAIN)) : 0;
  const t0 = AT + k * AGAIN;
  console.log('round', k, 'at', t0, 'now', now.toFixed(1));
  await until(t0 + 0.6);
  // the camera on the car each frame, from its chassis's pose in the last snapshot
  const follow = () => process.env.CAM === 'eyes' ? Promise.resolve(true) : page.evaluate(([model, cam, look]) => {
    const vs = window.__play.vehicles();
    let v = null;
    for (let i = vs.length - 1; i >= 0; i--) if (vs[i] && vs[i].model === model) { v = vs[i]; break; }
    if (!v || v.chassis == null) return false;
    const a = window.__play.pose(v.chassis);
    if (!a || a.length < 7) return false;
    const [x, y, z, qx, qy, qz, qw] = a;
    const rot = (p) => { // q * p
      const [px, py, pz] = p;
      const ix = qw * px + qy * pz - qz * py, iy = qw * py + qz * px - qx * pz, iz = qw * pz + qx * py - qy * px, iw = -qx * px - qy * py - qz * pz;
      return [ix * qw + iw * -qx + iy * -qz - iz * -qy, iy * qw + iw * -qy + iz * -qx - ix * -qz, iz * qw + iw * -qz + ix * -qy - iy * -qx];
    };
    // (yaw only: the camera does not roll with the car)
    const f = rot([0, 0, 1]); const h = Math.atan2(f[0], f[2]);
    const yawRot = (p) => [p[0] * Math.cos(h) + p[2] * Math.sin(h), p[1], -p[0] * Math.sin(h) + p[2] * Math.cos(h)];
    const e = yawRot(cam), l = yawRot(look);
    window.__play.cam([x + e[0], y + e[1], z + e[2], x + l[0], y + l[1], z + l[2]]);
    return true;
  }, [MODEL, CAM, LOOK]);
  // MEASURE=1: no pictures, only the page's time a frame, quiet (0.6 to QUIET s) and firing (FIRE_FROM s
  // to END), the camera held on the car
  // STILL=secs: one picture STILL s into the round (OUTDIR/still.png), the camera as CAM says
  if (process.env.STILL) {
    await until(t0 + Number(process.env.STILL));
    await follow(); await sleep(800);
    await page.screenshot({ path: path.join(out, 'still.png') });
    console.log('seen', JSON.stringify(await page.evaluate(() => { const me = window.__play.me(); const v = me ? window.__play.vehicles()[me.veh] : null; const el = document.getElementById('car-keys'); return { mode: me && me.mode, veh: me && me.veh, kits: v && v.kits, keys: v && v.keys, hidden: el.hidden, text: el.textContent.slice(0, 200) }; })));
    console.log('page errors:', JSON.stringify(errs));
    await browser.close();
    return;
  }
  if (process.env.MEASURE === '1') {
    const QUIET = Number(process.env.QUIET || 3), FIRE_FROM = Number(process.env.FIRE_FROM || 5);
    const med = (a) => { const t = a.slice().sort((x, y) => x - y); return t.length ? +t[Math.floor(t.length / 2)].toFixed(2) : null; };
    const mean = (a) => a.length ? +(a.reduce((x, y) => x + y, 0) / a.length).toFixed(2) : null;
    await follow();
    await page.evaluate(() => { window.__frameMs.length = 0; });
    await until(t0 + QUIET);
    const quiet = await page.evaluate(() => window.__frameMs.slice());
    await until(t0 + FIRE_FROM);
    await page.evaluate(() => { window.__frameMs.length = 0; });
    await until(t0 + END);
    const firing = await page.evaluate(() => window.__frameMs.slice());
    const fm = { quiet_median_ms: med(quiet), quiet_mean_ms: mean(quiet), quiet_frames: quiet.length, firing_median_ms: med(firing), firing_mean_ms: mean(firing), firing_frames: firing.length };
    fs.writeFileSync(path.join(out, 'measure.json'), JSON.stringify(fm));
    console.log('frame ms', JSON.stringify(fm));
    console.log('page errors:', JSON.stringify(errs));
    await browser.close();
    return;
  }
  if (process.env.MENU === '1') {
    await follow(); await sleep(1500);
    await page.screenshot({ path: path.join(out, 'fitted.png') });
    // (the server sends the station's menu at PLAY_KIT_MENU s into the round)
    await page.waitForFunction(() => window.__play.kitsOpen(), null, { timeout: 60000 });
    await sleep(500);
    await page.screenshot({ path: path.join(out, 'menu.png') });
    console.log('page errors:', JSON.stringify(errs));
    await browser.close();
    return;
  }
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  let n = 0;
  const QUIET = Number(process.env.QUIET || 2), FIRE_FROM = Number(process.env.FIRE_FROM || 4);
  const med = (a) => { const t = a.slice().sort((x, y) => x - y); return t.length ? +t[Math.floor(t.length / 2)].toFixed(2) : null; };
  let quiet = [], firing = [], phase = 0;
  await page.evaluate(() => { window.__frameMs.length = 0; });
  for (;;) {
    const s = (await serverS()) - t0;
    if (s > END) break;
    if (phase === 0 && s >= QUIET) { quiet = await page.evaluate(() => window.__frameMs.slice()); phase = 1; }
    if (phase === 1 && s >= FIRE_FROM) { await page.evaluate(() => { window.__frameMs.length = 0; }); phase = 2; }
    await follow();
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${s.toFixed(3)}\n`);
    n++;
  }
  if (phase === 2) firing = await page.evaluate(() => window.__frameMs.slice());
  const fm = { quiet_median_ms: med(quiet), quiet_frames: quiet.length, firing_median_ms: med(firing), firing_frames: firing.length, note: 'frames taken while screenshots were taken too' };
  fs.writeFileSync(path.join(out, 'frames.json'), JSON.stringify(fm));
  console.log('frame ms', JSON.stringify(fm));
  console.log('frames', n);
  console.log('page errors:', JSON.stringify(errs));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
