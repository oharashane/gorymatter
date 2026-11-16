// D-189: the robots' base filmed. node train/runs/base/film.js PORT OUTDIR
// CAM="ex,ey,ez,tx,ty,tz" a fixed camera, or CAM2 too for a straight move from CAM to CAM2 over the
// film; FOLLOW="dx,dy,dz" a camera that follows your own player from that offset (looking at them);
// DUR seconds (20); SUN=1 the sun pinned up. ACTS: what your player does, "secs:what;..." where what
// is yaw=R, look=R (pitch), E, slot=N, grab=1|0 (both hands), key=KeyW+ (held) or key=KeyW- (let go).
// Frames OUTDIR/f*.png and times.txt (each frame's server second from the first), for encode.sh.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const DUR = Number(process.env.DUR || 20), SUN = process.env.SUN === '1';
const num = (v) => (v ? v.split(',').map(Number) : null);
const CAM = num(process.env.CAM), CAM2 = num(process.env.CAM2), FOLLOW = num(process.env.FOLLOW);
const ACTS = (process.env.ACTS || '').split(';').filter(Boolean).map((a) => { const [t, w] = a.split(':'); return { t: Number(t), w, done: false }; });
(async () => {
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ['--use-angle=gl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); } catch (e) { /* none kept */ } document.cookie = `gm-name=${n}; path=/; max-age=86400; SameSite=Lax`; }, process.env.NAME || 'basecam');
  const errs = [];
  page.on('pageerror', (e) => { errs.push(e.message); console.log('page error:', e.message); });
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate((sun) => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(sun ? 1 : 0); }, SUN);
  const t0 = await page.evaluate(() => window.__play.serverT());
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  let n = 0;
  for (;;) {
    const s = (await page.evaluate(() => window.__play.serverT())) - t0;
    if (s > DUR) break;
    for (const a of ACTS) {
      if (a.done || s < a.t) continue;
      a.done = true;
      console.log(`at ${s.toFixed(2)} s: ${a.w}`);
      await page.evaluate((w) => {
        const P = window.__play;
        const [k, v] = w.split('=');
        if (k === 'yaw') P.setYaw(Number(v));
        else if (k === 'look') P.look(Number(v));
        else if (k === 'E') P.press('KeyE');
        else if (k === 'slot') P.slot(Number(v));
        else if (k === 'grab') P.grab(v === '1');
        else if (k === 'key') { const code = v.slice(0, -1); if (v.endsWith('+')) P.keys.add(code); else P.keys.delete(code); }
      }, a.w);
    }
    await page.evaluate(([cam, cam2, follow, k]) => {
      const P = window.__play;
      if (follow) {
        const me = P.me();
        if (!me) return;
        const f = me.feet;
        P.cam([f[0] + follow[0], f[1] + follow[1], f[2] + follow[2], f[0], f[1] + 1.1, f[2]]);
      } else if (cam) {
        const c = cam2 ? cam.map((v, i) => v + (cam2[i] - v) * k) : cam;
        P.cam(c);
      }
    }, [CAM, CAM2, FOLLOW, Math.min(1, s / DUR)]);
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${s.toFixed(3)}\n`);
    n++;
  }
  console.log('frames', n, 'page errors:', JSON.stringify(errs));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
