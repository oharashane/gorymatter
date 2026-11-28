// D-207: the robots' fire dog filmed (D-205's film.js, and FOLLOW_OBJ). node train/runs/firedog/film.js PORT OUTDIR
// FOLLOW_OBJ=ID with OBJ_OFF="dx,dy,dz": the camera that far (the world's axes) from object ID, looking at it;
// OBJ_OFF2 from SWITCH seconds on.
// WATCH_VEH=SLOT with WATCH_FROM="dx,dy,dz": the camera that far from player WATCH_ID (or your own) looking at vehicle SLOT.
// CAM="ex,ey,ez,tx,ty,tz" a fixed camera, or CAM2 too for a straight move from CAM to CAM2 over the
// film; FOLLOW="dx,dy,dz" a camera that follows your own player from that offset (looking at them);
// DUR seconds (20); SUN=1 the sun pinned up. ACTS: what your player does, "secs:what;..." where what
// is yaw=R, look=R (pitch), E, slot=N, grab=1|0 (both hands), key=KeyW+ (held) or key=KeyW- (let go),
// face=X,Z (turn to a place), goto=X,Z (turn to it and walk until within 0.35 m of it).
// FOLLOW_ID=N follows player N instead of your own. FOLLOW_VEH=SLOT follows vehicle SLOT from behind
// and above it (VEH_OFF="dx,dy,dz" in its frame, x its left, z its nose; 0,4.5,-11 unless given). NOSHOT=1 takes no frames (a page that only plays
// its part, ACTS, for another to film).
// Frames OUTDIR/f*.png and times.txt (each frame's server second from the first), for encode.sh.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const DUR = Number(process.env.DUR || 20), SUN = process.env.SUN === '1';
const num = (v) => (v ? v.split(',').map(Number) : null);
const CAM = num(process.env.CAM), CAM2 = num(process.env.CAM2), FOLLOW = num(process.env.FOLLOW);
const FOLLOW_ID = process.env.FOLLOW_ID ? Number(process.env.FOLLOW_ID) : null, NOSHOT = process.env.NOSHOT === '1';
const FOLLOW_VEH = process.env.FOLLOW_VEH ? Number(process.env.FOLLOW_VEH) : null, VEH_OFF = num(process.env.VEH_OFF) || [0, 4.5, -11];
// VEH_AT="dx,dy,dz": where in the followed vehicle's frame the camera looks (4 m ahead of it, 0.8 up, unless given)
const VEH_AT = num(process.env.VEH_AT) || [0, 0.8, 4];
const WATCH_VEH = process.env.WATCH_VEH ? Number(process.env.WATCH_VEH) : null, WATCH_FROM = num(process.env.WATCH_FROM) || [3, 1.6, 3];
const FOLLOW_OBJ = process.env.FOLLOW_OBJ ? Number(process.env.FOLLOW_OBJ) : null, OBJ_OFF = num(process.env.OBJ_OFF) || [4, 2, -5], OBJ_OFF2 = num(process.env.OBJ_OFF2);
const WATCH_ID = process.env.WATCH_ID ? Number(process.env.WATCH_ID) : null;
// SWITCH=S: the vehicle followed (FOLLOW_VEH) until S seconds, then watched (WATCH_VEH)
const SWITCH = process.env.SWITCH ? Number(process.env.SWITCH) : null;
// VEH_OFF2="dx,dy,dz": from SWITCH on, the followed vehicle seen from there in its frame instead (in front of it and below: its guns firing at you)
const VEH_OFF2 = num(process.env.VEH_OFF2);
let going = null, was = null, held = false;
const HOLD = process.env.HOLD ? Number(process.env.HOLD) : 0;
const ACTS = (process.env.ACTS || '').split(';').filter(Boolean).map((a) => { const [t, w] = a.split(':'); return { t: Number(t), w, done: false }; });
(async () => {
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  // VIEW="w,h": the page's size (1280,720 unless given; a phone-sized film takes its frames small)
  const VIEW = num(process.env.VIEW) || [1280, 720];
  const page = await browser.newPage({ viewport: { width: VIEW[0], height: VIEW[1] } });
  await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); } catch (e) { /* none kept */ } document.cookie = `gm-name=${n}; path=/; max-age=86400; SameSite=Lax`; }, process.env.NAME || 'firedogcam');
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
        else if (k === 'face' || k === 'goto') {
          const [x, z] = v.split(',').map(Number); const f = P.me().feet;
          P.setYaw(Math.atan2(-(x - f[0]), -(z - f[2])));
          if (k === 'goto') P.keys.add('KeyW');
        }
      }, a.w);
      if (a.w.startsWith('goto=')) going = a.w.slice(5).split(',').map(Number);
    }
    if (going) {
      const done = await page.evaluate(([x, z]) => {
        const P = window.__play; const f = P.me().feet;
        const d = Math.hypot(x - f[0], z - f[2]);
        if (d < 0.35) { P.keys.delete('KeyW'); return true; }
        P.setYaw(Math.atan2(-(x - f[0]), -(z - f[2])));
        return false;
      }, going);
      if (done) going = null;
    }
    if (NOSHOT) { await sleep(40); continue; }
    if (FOLLOW_OBJ != null && !held) {
      // (HOLD=V: once the object goes faster than V m/s, thrown by a blast, the camera stays where it was)
      const o = await page.evaluate(([id, off]) => {
        const P = window.__play, o = P.objAt(id);
        if (o) P.cam([o[0] + off[0], o[1] + off[1], o[2] + off[2], o[0], o[1] + 0.15, o[2]]);
        return o;
      }, [FOLLOW_OBJ, OBJ_OFF2 && SWITCH != null && s >= SWITCH ? OBJ_OFF2 : OBJ_OFF]);
      if (o && was && HOLD && s > was.s + 0.01 && Math.hypot(o[0] - was.o[0], o[1] - was.o[1], o[2] - was.o[2]) / (s - was.s) > HOLD) {
        held = true;
        const off = OBJ_OFF, w = was.o;
        await page.evaluate((c) => window.__play.cam(c), [w[0] + off[0] * 1.6, w[1] + off[1] * 1.6, w[2] + off[2] * 1.6, w[0], w[1] + 0.15, w[2]]);
        console.log(`at ${s.toFixed(2)} s: the camera holds`);
      }
      if (o) was = { o, s };
    }
    const watching = WATCH_VEH != null && (SWITCH == null || s >= SWITCH);
    if (FOLLOW_OBJ == null) await page.evaluate(([cam, cam2, follow, k, fid, fveh, voff, vat, wveh, wfrom, wid]) => {
      const P = window.__play;
      if (wveh != null) {
        const v = P.vehicles()[wveh];
        const o = v && v.chassis != null ? P.objAt(v.chassis) : null;
        const me = wid == null ? P.me() : P.players().find((q) => q.id === wid);
        if (!o || !me) return;
        const f = me.feet;
        P.cam([f[0] + wfrom[0], f[1] + wfrom[1], f[2] + wfrom[2], o[0], o[1] + 0.5, o[2]]);
      } else if (fveh != null) {
        const v = P.vehicles()[fveh];
        const o = v && v.chassis != null ? P.objAt(v.chassis) : null;
        if (!o) return;
        const [x, y, z, qx, qy, qz, qw] = o;
        // (its heading only: the camera level behind it whatever it does)
        const fx = 2 * (qx * qz + qw * qy), fz = 1 - 2 * (qx * qx + qy * qy), n = Math.hypot(fx, fz) || 1;
        const ax = fx / n, az = fz / n, lx = az, lz = -ax;
        P.cam([x + lx * voff[0] + ax * voff[2], y + voff[1], z + lz * voff[0] + az * voff[2], x + lx * vat[0] + ax * vat[2], y + vat[1], z + lz * vat[0] + az * vat[2]]);
      } else if (follow) {
        const me = fid == null ? P.me() : P.players().find((q) => q.id === fid);
        if (!me) return;
        const f = me.feet;
        P.cam([f[0] + follow[0], f[1] + follow[1], f[2] + follow[2], f[0], f[1] + 1.1, f[2]]);
      } else if (cam) {
        const c = cam2 ? cam.map((v, i) => v + (cam2[i] - v) * k) : cam;
        P.cam(c);
      }
    }, [CAM, CAM2, FOLLOW, Math.min(1, s / DUR), FOLLOW_ID, watching ? null : FOLLOW_VEH, VEH_OFF2 && SWITCH != null && s >= SWITCH ? VEH_OFF2 : VEH_OFF, VEH_OFF2 && SWITCH != null && s >= SWITCH ? [0, 0, 0] : VEH_AT, watching ? WATCH_VEH : null, WATCH_FROM, WATCH_ID]);
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${s.toFixed(3)}\n`);
    n++;
  }
  console.log('frames', n, 'page errors:', JSON.stringify(errs));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
