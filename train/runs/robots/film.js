// D-183: a black robot filmed walking. node train/runs/robots/film.js PORT OUTDIR
// VIEW side|front|three (the camera beside it, ahead of it looking back, or ahead at its
// three-quarter), DIST metres off (5.5), UP eye height over its pelvis (0.4), ROBOT which robot
// (0: the first the server made), DUR seconds (28), SUN=1 the sun pinned up. The camera follows the
// robot's pelvis (ROBOT=last: the newest, made after it began looking), its heading smoothed, so a turn swings the view round with it. Frames
// OUTDIR/f*.png and times.txt (each frame's server second from the first), for encode.sh.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const VIEW = process.env.VIEW || 'side', DIST = Number(process.env.DIST || 5.5), UP = Number(process.env.UP || 0.4);
const ROBOT = Number(process.env.ROBOT || 0), DUR = Number(process.env.DUR || 28), SUN = process.env.SUN === '1';
(async () => {
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  // (a name, as every page needs one to join, D-157's second addition)
  await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); } catch (e) { /* none kept */ } document.cookie = `gm-name=${n}; path=/; max-age=86400; SameSite=Lax`; }, 'robotcam');
  const errs = [];
  page.on('pageerror', (e) => { errs.push(e.message); console.log('page error:', e.message); });
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate((sun) => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(sun ? 1 : 0); }, SUN);
  // the robots' pelvises: the objects whose part is a robot's pelvis
  // (ROBOT=last: the robot made after the page began looking, the newest; robotrun's scene)
  const LAST = process.env.ROBOT === 'last';
  let pelvis = null, first = null;
  for (let tries = 0; tries < 200 && pelvis == null; tries++) {
    const found = await page.evaluate(() => {
      const found = [];
      for (let id = 0; id < 20000; id++) {
        const info = window.__play.objInfo(id);
        if (!info) continue;
        const c = JSON.parse(info)[0];
        if (c && c.robot != null && c.part === 'pelvis') found.push([c.robot, id]);
      }
      found.sort((a, b) => a[0] - b[0]);
      return found;
    });
    if (LAST) {
      if (first == null) first = found.length;
      else if (found.length > first) pelvis = found[found.length - 1][1];
    } else if (found.length > ROBOT) pelvis = found[ROBOT][1];
    if (pelvis == null) await sleep(250);
  }
  if (pelvis == null) { console.log('FAILED no robot'); await browser.close(); process.exit(1); }
  console.log('following object', pelvis);
  const t0 = await page.evaluate(() => window.__play.serverT());
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  let n = 0;
  for (;;) {
    const s = (await page.evaluate(() => window.__play.serverT())) - t0;
    if (s > DUR) break;
    await page.evaluate(([id, view, dist, up]) => {
      const p = window.__play.objAt(id);
      if (!p) return;
      const [x, y, z, qx, qy, qz, qw] = p;
      // the pelvis's facing, flat (its +Z turned by its rotation), smoothed
      const fx = 2 * (qx * qz + qw * qy), fz = 1 - 2 * (qx * qx + qy * qy);
      const yaw = Math.atan2(fx, fz);
      const st = window.__robotCam || (window.__robotCam = { yaw, x, z, y });
      let d = yaw - st.yaw; while (d > Math.PI) d -= 2 * Math.PI; while (d < -Math.PI) d += 2 * Math.PI;
      st.yaw += d * 0.04; st.x += (x - st.x) * 0.25; st.z += (z - st.z) * 0.25; st.y += (y - st.y) * 0.1;
      const F = [Math.sin(st.yaw), Math.cos(st.yaw)], R = [Math.cos(st.yaw), -Math.sin(st.yaw)];
      let ex, ez;
      if (view === 'side') { ex = st.x - R[0] * dist; ez = st.z - R[1] * dist; }
      else if (view === 'front') { ex = st.x + F[0] * dist; ez = st.z + F[1] * dist; }
      else { ex = st.x + (F[0] * 0.8 - R[0] * 0.6) * dist; ez = st.z + (F[1] * 0.8 - R[1] * 0.6) * dist; }
      window.__play.cam([ex, st.y + up, ez, st.x, st.y - 0.1, st.z]);
    }, [pelvis, VIEW, DIST, UP]);
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${s.toFixed(3)}\n`);
    n++;
  }
  console.log('frames', n, 'page errors:', JSON.stringify(errs));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
