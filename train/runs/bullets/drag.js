// D-198's addition's films: rounds that slow in the air (the `round_drag` setting). Two headless
// Chromium pages on a server of this build (`drag.sh`): alpha, the one with the gun, joins first;
// film joins second and films from a camera of its own (what any other player's page draws), by
// day, each frame's caption in OUTDIR/seen/captions.txt (frame, round ends shown, caption).
//   node train/runs/bullets/drag.js PORT OUTDIR SCENE SETTINGS_FILE
// SCENE: up (the gun `GUN`, pistol or rifle, fired as near straight up as the view goes, 83 degrees: the
// camera follows each round up and back down, its time and speed in the corner, held on where it
// lands), drop (the rifle at a wall 418 m off, once without drag and once with: the two rounds'
// last 20 m left drawn where they struck, filmed beside the wall).
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, scene, settingsFile] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));
const mph = (v) => Math.round(v * 2.23694);
const setDrag = (on) => fs.writeFileSync(settingsFile, JSON.stringify({ settings: { round_drag: on ? 1 : 0 } }));
fs.mkdirSync(path.join(out, 'seen'), { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl', '--ignore-gpu-blocklist', '--enable-gpu'] });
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
  await F(() => window.__play.flyTTL(62));
  const aid = await A(() => window.__play.you());
  await sleep(1500);
  const me = await F((id) => window.__play.players().find((p) => p.id === id), aid);
  const eye = [me.feet[0], me.feet[1] + 1.62, me.feet[2]];
  const n = { seen: 0 };
  const t0 = Date.now();
  fs.writeFileSync(path.join(out, 'seen', 'times.txt'), '');
  fs.writeFileSync(path.join(out, 'seen', 'captions.txt'), '');
  let caption = '';
  const frame = async () => {
    const fx = await F(() => window.__fxN || 0);
    await film.screenshot({ path: path.join(out, 'seen', `f${String(n.seen).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'seen', 'times.txt'), `${n.seen} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    fs.appendFileSync(path.join(out, 'seen', 'captions.txt'), `${n.seen}\t${fx}\t${caption}\n`);
    n.seen++;
  };
  const filmFor = async (ms) => { const end = Date.now() + ms; while (Date.now() < end) await frame(); };
  const fire = () => A(() => { document.dispatchEvent(new MouseEvent('mousedown', { button: 0 })); document.dispatchEvent(new MouseEvent('mouseup', { button: 0 })); });
  const got = (since, ks) => F(([s, ks]) => window.__got.filter((g) => g.t > s && ks.includes(g.e.k)).map((g) => g.e), [since, ks]);
  const log = [];
  if (scene === 'up') {
    setDrag(true);
    await sleep(2500);
    for (const name of [process.env.GUN || 'pistol']) {
      // (the gun in hand: the server gives alpha the scene's guns; the rifle is taken from the ground)
      if (name === 'rifle') {
        await A(() => window.__play.aim(true));
      }
      // (toward the town's middle, so the rifle's round, 600 m on, comes down in the town)
      const yawUp = Math.atan2(me.feet[0], me.feet[2]);
      await A((y) => { window.__play.setYaw(y); window.__play.look(1.45); }, yawUp);
      await F((c) => window.__play.cam(c), [eye[0] + 5, eye[1] + 1, eye[2] + 5, eye[0], eye[1] + 6, eye[2]]);
      caption = `${name}, fired almost straight up (83 degrees), drag on`;
      await filmFor(1200);
      const since = await F(() => performance.now());
      await fire();
      let landed = null, last = null, low = null;
      const end = Date.now() + 62000;
      while (Date.now() < end) {
        const fl = await F(() => window.__play.flying());
        const ev = await got(since, ['impact', 'spent']);
        const shotEv = (await got(since, ['shot']))[0];
        const mine = shotEv ? fl.filter((f) => f.s === shotEv.s) : [];
        const f = mine[mine.length - 1];
        if (f && f.at) {
          last = f;
          const up = f.at[1] - me.feet[1];
          if (up > 25 || f.t < 1) {
            // (the camera 12 m from the round, over it and to its side, looking down past it at the
            // town below)
            await F((c) => window.__play.cam(c), [f.at[0] + 8, f.at[1] + 5, f.at[2] + 8, f.at[0], f.at[1], f.at[2]]);
          } else if (!low) {
            // (near the ground: a camera on it 7 m from where the round comes down, looking up at it)
            low = [f.at[0] + 4, 1.3, f.at[2] + 3, f.at[0], 1.4, f.at[2]];
            await F((c) => window.__play.cam(c), low);
          }
          const fast = f.t > 1.5 && up > 60 ? ' (shown 4x fast)' : '';
          caption = `${name}: ${Math.max(0, f.t).toFixed(1)} s, ${mph(f.speed)} mph, ${Math.round(up * 3.28084)} ft up${fast}`;
        }
        if (ev.length && !landed) {
          landed = ev[0];
          const at = landed.ends ? landed.ends[0] : landed.at;
          if (!low) await F((c) => window.__play.cam(c), [at[0] + 4, at[1] + 1.8, at[2] + 4, at[0], at[1], at[2]]);
          const spd = landed.spd ? landed.spd[0] : (last ? last.speed : 0);
          const t = last ? last.t : 0;
          const away = Math.hypot(at[0] - eye[0], at[2] - eye[2]);
          caption = `${name} came down after ${t.toFixed(1)} s at ${mph(spd)} mph, ${Math.round(away)} m away`;
          log.push({ name, kind: landed.k, m: landed.m, spd, j: landed.j, t, away, at });
          await filmFor(2500);
          break;
        }
        await frame();
      }
    }
  } else {
    // drop: the rifle at the far wall, without drag then with, the camera beside the wall
    const job = JSON.parse(process.env.FILM_JOB);
    const d = [job.at[0] - eye[0], job.at[1] - eye[1], job.at[2] - eye[2]];
    const yaw = Math.atan2(-d[0], -d[2]), pitch = Math.atan2(d[1], Math.hypot(d[0], d[2]));
    await F(() => window.__play.flyTrail(0.03, 40));
    await F((k) => window.__play.flySlow(k), job.slow || 10);
    await F((c) => window.__play.cam(c), job.cam);
    for (const on of [false, true]) {
      setDrag(on);
      await sleep(2500);
      await A(() => window.__play.reload());
      await sleep(1300);
      await A(() => window.__play.aim(true));
      await sleep(700);
      await A(([y, p]) => { window.__play.setYaw(y); window.__play.look(p); }, [yaw, pitch]);
      await sleep(700);
      caption = on ? 'the same shot with drag on, slowed 10x' : `rifle at a wall ${Math.round(Math.hypot(d[0], d[2]))} m off, no drag, slowed 10x`;
      await filmFor(800);
      const since = await F(() => performance.now());
      await fire();
      await filmFor(job.ms || 7000);
      const ev = (await got(since, ['impact'])).filter((e) => e.kind === 'rifle');
      if (ev.length) log.push({ drag: on, at: ev[0].ends[0], spd: ev[0].spd ? ev[0].spd[0] : null, j: ev[0].j ? ev[0].j[0] : null, m: ev[0].m });
    }
    if (log.length === 2) {
      const lower = log[0].at[1] - log[1].at[1];
      caption = `with drag it struck ${lower.toFixed(2)} m (${(lower / 0.3048).toFixed(1)} ft) lower`;
      await filmFor(3000);
    }
  }
  console.log('log', JSON.stringify(log));
  console.log(JSON.stringify({ frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
