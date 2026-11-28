// D-154: the robot driver filmed. node train/runs/robot/film.js PORT OUTDIR
// CAM the camera (eye x, y, z, target x, y, z), or FOLLOW=veh,dx,dy,dz,tx,ty,tz to ride beside a
// vehicle in its frame (eye and target offsets from its chassis; veh -1 the robot's trash truck,
// -2 its sedan); FROM the server's second to start
// filming (waits for it), DUR how long (s), SUN=1 the sun pinned up. TAKE=secs: at that server second
// the page's player looks at the nearest robot's car's nearer door (walks WALK s toward it) and
// presses E (the valet). STILLS
// writes only a frame a second. WINDOW=dist,side,up: the camera before the drive-through's robot. Frames OUTDIR/f*.png and times.txt (each frame's server second from
// FROM), for ffmpeg at their own times.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const CAM = (process.env.CAM || '').split(',').filter(Boolean).map(Number);
const FOLLOW = (process.env.FOLLOW || '').split(',').filter(Boolean).map(Number);
let FROM = Number(process.env.FROM || 0); const DUR = Number(process.env.DUR || 10), TAKE = Number(process.env.TAKE || -1);
const SUN = process.env.SUN === '1';
(async () => {
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  // (a name, as every page needs one to join now, D-157's second addition)
  await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); } catch (e) { /* none kept */ } document.cookie = `gm-name=${n}; path=/; max-age=86400; SameSite=Lax`; }, 'film');
  const errs = [];
  page.on('pageerror', (e) => { errs.push(e.message); console.log('page error:', e.message); });
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate((sun) => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(sun ? 1 : 0); }, SUN);
  const serverS = () => page.evaluate(() => window.__play.serverT());
  const cam = async () => {
    if (FOLLOW.length) await page.evaluate((f) => { let vi = f[0]; if (vi < 0) { const r = window.__play.robots().find((r) => r.rec && r.rec.kind === 0 && r.here && (window.__play.vehicles()[r.rec.veh] || {}).model === (f[0] === -2 ? 'sedan' : 'trash')); if (!r) return; vi = r.rec.veh; } const v = window.__play.vehicles()[vi]; if (!v) return; const p = window.__play.pose(v.chassis); if (!p) return; const q = { x: p[3], y: p[4], z: p[5], w: p[6] }; const rot = (x, y, z) => { const ix = q.w * x + q.y * z - q.z * y, iy = q.w * y + q.z * x - q.x * z, iz = q.w * z + q.x * y - q.y * x, iw = -q.x * x - q.y * y - q.z * z; return [ix * q.w + iw * -q.x + iy * -q.z - iz * -q.y, iy * q.w + iw * -q.y + iz * -q.x - ix * -q.z, iz * q.w + iw * -q.z + ix * -q.y - iy * -q.x]; }; const e = rot(f[1], f[2], f[3]), t = rot(f[4], f[5], f[6]); window.__play.cam([p[0] + e[0], p[1] + e[1], p[2] + e[2], p[0] + t[0], p[1] + t[1], p[2] + t[2]]); }, FOLLOW);
    else if (process.env.WINDOW) await page.evaluate((w) => { const r = window.__play.robots().find((r) => r.rec && r.rec.kind === 1); if (!r) return; const f = r.rec.facing, a = r.rec.at, [d, side, up] = w.split(',').map(Number); const fx = Math.sin(f), fz = Math.cos(f); window.__play.cam([a[0] + fx * d - fz * side, a[1] + up, a[2] + fz * d + fx * side, a[0], a[1] - 0.25, a[2]]); }, process.env.WINDOW);
    else if (CAM.length) await page.evaluate((c) => window.__play.cam(c), CAM);
  };
  await cam();
  // (FROM below 0: from now)
  if (FROM < 0) FROM = (await serverS()) + 1.5;
  while ((await serverS()) < FROM - 0.3) { await cam(); await sleep(60); }
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  let n = 0, took = false, lastStill = -1;
  for (;;) {
    const s = (await serverS()) - FROM;
    if (s > DUR) break;
    await cam();
    if (TAKE >= 0 && !took && s + FROM >= TAKE) {
      took = true;
      const aimAt = () => {
        const me = window.__play.me(); const rs = window.__play.robots().filter((r) => r.rec && r.rec.kind === 0 && r.here);
        if (!me || !rs.length) return 'no robot';
        const eye = [me.feet[0], me.feet[1] + 1.6, me.feet[2]];
        const r = rs.sort((a, b) => Math.hypot(a.at[0] - eye[0], a.at[2] - eye[2]) - Math.hypot(b.at[0] - eye[0], b.at[2] - eye[2]))[0];
        // (its door: a little below and ahead of its eyes, on its side)
        const d = [r.at[0] - eye[0], r.at[1] - 0.5 - eye[1], r.at[2] - eye[2]], h = Math.hypot(d[0], d[2]);
        window.__play.setYaw(Math.atan2(-d[0], -d[2])); window.__play.look(Math.atan2(d[1], h));
        return 'aimed ' + h.toFixed(2) + ' m';
      };
      const how = await page.evaluate(aimAt);
      console.log('take:', how);
      // (WALK s toward it first, looking at it again after)
      if (Number(process.env.WALK || 0) > 0) { await page.keyboard.down('KeyW'); await sleep(Number(process.env.WALK) * 1000); await page.keyboard.up('KeyW'); await sleep(400); console.log('take again:', await page.evaluate(aimAt)); }
      await sleep(250);
      await page.keyboard.press('KeyE');
    }
    if (process.env.STILLS) { if (Math.floor(s) === lastStill) { await sleep(50); continue; } lastStill = Math.floor(s); }
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${s.toFixed(3)}\n`);
    n++;
  }
  const info = await page.evaluate(() => ({ robots: window.__play.robots().map((r) => ({ id: r.id, here: r.here, shown: r.shown, hurt: r.rec && r.rec.hurt })), mode: (window.__play.me() || {}).mode }));
  console.log('frames', n, JSON.stringify(info));
  console.log('page errors:', JSON.stringify(errs));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
