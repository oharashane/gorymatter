// D-198's films: rounds that fly. Two headless Chromium pages on a server of this build
// (`scenes.sh`): alpha, the one with the gun, joins first; film joins second and films from a camera
// of its own (seen-*.png, what any other player's page draws of alpha's round). By day (the sun
// pinned), the tracers' clock slowed `SLOW` times on film's page so a round crossing 100 m in a
// tenth of a second can be seen at all (the arc and where it lands are the server's, unchanged).
//   node train/runs/bullets/film.js PORT OUTDIR SCENE
// SCENE: range (the rifle down the range's far lane, 100 m, from the firing line; the camera beside
// the lane, looking down it), glance (the pistol along a parked car's side at a shallow angle: the
// round glances off with sparks and goes on; the camera beside the car).
// Frames OUTDIR/seen/f*.png with times.txt (for carguns/mp4.sh); prints the shot's events.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, scene] = process.argv;
const SLOW = Number(process.env.SLOW || 20);
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));
fs.mkdirSync(path.join(out, 'seen'), { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const errs = [];
  const open = async (name) => {
    const ctx = await browser.newContext({ viewport: { width: 960, height: 540 } });
    const page = await ctx.newPage();
    await page.addInitScript((n) => {
      try { localStorage.setItem('gm-name', n); } catch (e) { /* none kept */ }
      document.cookie = `gm-name=${n}; path=/; max-age=86400; SameSite=Lax`;
      const W = window.WebSocket;
      window.__got = [];
      window.WebSocket = function (u, p) {
        const ws = new W(u, p);
        ws.addEventListener('message', (ev) => {
          if (typeof ev.data !== 'string') return;
          try { const m = JSON.parse(ev.data); if (m.ev) for (const e of m.ev) window.__got.push({ t: performance.now(), e }); } catch (err) { /* not ours */ }
        });
        return ws;
      };
      window.WebSocket.prototype = W.prototype;
      for (const k of ['CONNECTING', 'OPEN', 'CLOSING', 'CLOSED']) window.WebSocket[k] = W[k];
      Object.defineProperty(document, 'pointerLockElement', { get: () => document.getElementById('view') });
    }, name);
    page.on('pageerror', (e) => errs.push(`${name}: ${e.message}`));
    await page.goto(`http://127.0.0.1:${port}/`);
    await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10 && window.__play.me(), null, { timeout: 600000 });
    await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
    return page;
  };
  const alpha = await open('alpha');
  const film = await open('film');
  const A = (f, a) => alpha.evaluate(f, a);
  const F = (f, a) => film.evaluate(f, a);
  await F((k) => window.__play.flySlow(k), SLOW);
  const aid = await A(() => window.__play.you());
  await sleep(1500);
  const me = await F((id) => window.__play.players().find((p) => p.id === id), aid);
  const f0 = me.feet;
  const eye = [f0[0], f0[1] + 1.62, f0[2]];
  // where to aim, and where the camera stands
  const job = JSON.parse(process.env.FILM_JOB || '{}');
  // (the vehicles near the aim, as the page has them: model, place, turn)
  const cars = await F((near) => window.__play.vehicles().map((v, i) => ({ i, model: v.model, at: v.chassis != null ? window.__play.objAt(v.chassis) : null })).filter((v) => v.at && Math.hypot(v.at[0] - near[0], v.at[2] - near[2]) < 12), job.at);
  console.log('cars', JSON.stringify(cars));
  const at = job.at;
  const d = [at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]];
  const yaw = Math.atan2(-d[0], -d[2]), pitch = Math.atan2(d[1], Math.hypot(d[0], d[2]));
  await A(([y, p]) => { window.__play.setYaw(y); window.__play.look(p); }, [yaw, pitch]);
  let aimNow = [yaw, pitch];
  // (`seek`: the look nearest the aim that meets what alpha's page draws within `r` m of `near`, the
  // flank of whatever car is parked there today, D-176's town changing day by day)
  if (job.seek) {
    await sleep(800);
    const best = await A(([y0, p0, near, r]) => {
      let b = null;
      for (let dy = -0.12; dy <= 0.12; dy += 0.004) for (let dp = -0.06; dp <= 0.06; dp += 0.004) {
        const h = window.__play.hitAt(y0 + dy, p0 + dp, 40);
        if (!h) continue;
        const d = Math.hypot(h[0] - near[0], h[2] - near[2]);
        if (d < r && h[1] > 0.3 && (!b || Math.abs(dy) + Math.abs(dp) < b.k)) b = { y: y0 + dy, p: p0 + dp, h, k: Math.abs(dy) + Math.abs(dp) };
      }
      return b;
    }, [yaw, pitch, job.seek.near, job.seek.r]);
    console.log('seek', JSON.stringify(best));
    if (best) await A(([y, p]) => { window.__play.setYaw(y); window.__play.look(p); }, [best.y, best.p]);
    if (best) aimNow = [best.y, best.p];
  }
  await F((c) => window.__play.cam(c), job.cam || job.cuts[0].cam);
  if (job.aim) await A(() => window.__play.aim(true));
  await sleep(1200);
  const n = { seen: 0 };
  const t0 = Date.now();
  fs.writeFileSync(path.join(out, 'seen', 'times.txt'), '');
  fs.writeFileSync(path.join(out, 'seen', 'captions.txt'), '');
  let caption = '';
  const frame = async () => {
    const parts = await F(() => window.__fxN || 0);
    await film.screenshot({ path: path.join(out, 'seen', `f${String(n.seen).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'seen', 'times.txt'), `${n.seen} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    fs.appendFileSync(path.join(out, 'seen', 'captions.txt'), `${n.seen}\t${parts}\t${caption}\n`);
    n.seen++;
  };
  const filmFor = async (ms) => { const end = Date.now() + ms; while (Date.now() < end) await frame(); };
  const since = await F(() => performance.now());
  // the cuts: each a camera, the tracers' slowing, a caption, how long; `fire` shoots at its start
  // (a rifle's bolt worked between), `cam2` switches the camera `at` ms after its start
  const cuts = job.cuts || [{ cam: job.cam, slow: SLOW, ms: job.ms || 4000, fire: true, caption: job.caption || '' }];
  for (const [ci, c] of cuts.entries()) {
    await F((cam) => window.__play.cam(cam), c.cam);
    await F((k) => window.__play.flySlow(k), c.slow || 1);
    caption = c.caption || '';
    if (c.fire && ci > 0 && job.bolt) { await A(() => window.__play.reload()); await sleep(1300); if (job.aim) { await A(() => window.__play.aim(true)); await sleep(700); } }
    // (the sights put back on the mark: the last kick's kept climb taken out)
    if (c.fire && ci > 0) { await A(([y, p]) => { window.__play.setYaw(y); window.__play.look(p); }, aimNow); await sleep(500); }
    await filmFor(c.lead ?? 600);
    if (c.fire) await A(() => { document.dispatchEvent(new MouseEvent('mousedown', { button: 0 })); document.dispatchEvent(new MouseEvent('mouseup', { button: 0 })); });
    if (c.cam2) { await filmFor(c.at); await F((cam) => window.__play.cam(cam), c.cam2); caption = c.caption2 || caption; await filmFor(c.ms - c.at); } else await filmFor(c.ms);
  }
  const evs = await F((s) => window.__got.filter((g) => g.t > s && ['shot', 'impact', 'glance'].includes(g.e.k)).map((g) => g.e), since);
  console.log('events', JSON.stringify(evs));
  // console.log('kinds', JSON.stringify(await F((s) => window.__got.filter((g) => g.t > s).map((g) => [Math.round(g.t - s), g.e.k]), since)));
  await film.screenshot({ path: path.join(out, 'seen-last.png') });
  console.log(JSON.stringify({ frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
