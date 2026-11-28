// Films one in-game scenario from the real game page (demo/scenarios/record.sh runs it, with a
// play server started for it): the page loads in a headless Chromium on the GPU, the scene is
// staged (a crash demo the server fires at a set time, or the player walking up to the spider),
// a camera follows it, and every frame the page draws is kept with the time it was drawn
// (Chrome's screencast). ffmpeg then lays the frames on those times, so the video runs at the
// game's own speed whatever the capture rate was; the rate actually captured is written down.
//
//     node record.js <spec.json> <port> <t0 epoch ms: the server's first tick> <out dir>
const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');

const [,, specPath, port, t0s, outDir] = process.argv;
const spec = JSON.parse(fs.readFileSync(specPath, 'utf8'));
const t0 = Number(t0s);
const W = spec.width || 1280, H = spec.height || 720;
const frames = path.resolve(outDir, 'frames-' + spec.id);
fs.rmSync(frames, { recursive: true, force: true });
fs.mkdirSync(frames, { recursive: true });

const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));
const serverTime = () => (Date.now() - t0) / 1000;

(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: W, height: H } });
  page.on('pageerror', (e) => console.log('page error:', e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 120000 });
  const renderer = await page.evaluate(() => { const c = document.createElement('canvas').getContext('webgl2'); const d = c && c.getExtension('WEBGL_debug_renderer_info'); return d ? c.getParameter(d.UNMASKED_RENDERER_WEBGL) : 'unknown'; });
  console.log(`ready at ${serverTime().toFixed(1)} s server time, ${renderer}`);
  if (!/NVIDIA|AMD|Intel/.test(renderer)) console.log('warning: not on the GPU; the capture will be slow');
  // the page as a player sees it, the click-to-play cover gone; a label in a corner
  await page.evaluate((spec) => {
    document.getElementById('lock').hidden = true;
    window.__play.moon(spec.moon === undefined ? 0.3 : spec.moon);
    const st = document.createElement('style');
    st.textContent = '#rec-label{position:fixed;left:16px;top:12px;font:600 15px/1.3 ui-monospace,Menlo,monospace;color:#f2e8d8;background:rgba(14,12,20,.62);padding:5px 9px;border-left:3px solid #e0632a;pointer-events:none;z-index:99}' +
      // (from your eyes the bunny-hop meter and the speed stay; the frame rate and the connection go,
      // D-103; the help is on the pause screen, which is not filmed)
      (spec.hud ? '.status{display:none!important}' : '.status,.speed,.hop{display:none!important}');
    document.head.appendChild(st);
    const l = document.createElement('div'); l.id = 'rec-label'; l.hidden = true; document.body.appendChild(l);
    window.__rec = { label: (t) => { l.textContent = t; l.hidden = !t; } };
  }, spec);

  // ---- the camera, run in the page every frame (no lag through the test driver) ----------
  await page.evaluate(() => {
    const R = window.__rec;
    // a pose [x,y,z,qx,qy,qz,qw] turning a local [forward, up, left] offset into the world
    R.rot = (q, v) => {
      const [qx, qy, qz, qw] = q, [vx, vy, vz] = v;
      const ix = qw * vx + qy * vz - qz * vy, iy = qw * vy + qz * vx - qx * vz, iz = qw * vz + qx * vy - qy * vx, iw = -qx * vx - qy * vy - qz * vz;
      return [ix * qw + iw * -qx + iy * -qz - iz * -qy, iy * qw + iw * -qy + iz * -qx - ix * -qz, iz * qw + iw * -qz + ix * -qy - iy * -qx];
    };
    R.place = (p, off) => {
      const f = R.rot(p.slice(3), [0, 0, 1]), l = R.rot(p.slice(3), [1, 0, 0]);
      const fl = Math.hypot(f[0], f[2]) || 1, ll = Math.hypot(l[0], l[2]) || 1;
      return [p[0] + f[0] / fl * off[0] + l[0] / ll * off[2], p[1] + off[1], p[2] + f[2] / fl * off[0] + l[2] / ll * off[2]];
    };
    R.cam = null; R.smooth = null;
    const tick = () => {
      if (R.cam) {
        const c = R.cam();
        if (c) {
          if (R.smooth && R.smoothK) for (let i = 0; i < 6; i++) R.smooth[i] += (c[i] - R.smooth[i]) * R.smoothK;
          else R.smooth = c.slice();
          window.__play.cam(R.smooth);
        }
      }
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });

  // ---- capture: the screencast, each frame kept with its time -----------------------------
  const cdp = await page.context().newCDPSession(page);
  const shots = [];
  let capturing = false;
  cdp.on('Page.screencastFrame', async (f) => {
    try { await cdp.send('Page.screencastFrameAck', { sessionId: f.sessionId }); } catch (e) { /* closing */ }
    if (!capturing) return;
    const file = path.join(frames, String(shots.length).padStart(5, '0') + '.jpg');
    fs.writeFileSync(file, Buffer.from(f.data, 'base64'));
    shots.push({ file, t: f.metadata.timestamp });
  });
  const start = async () => { capturing = true; await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 88, maxWidth: W, maxHeight: H, everyNthFrame: 1 }); };
  const stop = async () => { capturing = false; await cdp.send('Page.stopScreencast'); };
  const marks = {};
  const mark = (name) => { if (shots.length) marks[name] = shots[shots.length - 1].t - shots[0].t; };

  // ---- the stagings ------------------------------------------------------------------------
  if (spec.stage === 'crash') {
    // a car the server sends into a wall at `event_at` s (PLAY_BEAM_DEMO / PLAY_SHEET_DEMO)
    const v = await page.evaluate((m) => { const vs = window.__play.vehicles(); const i = vs.findIndex((x) => x.model === m); return i >= 0 ? vs[i].chassis : null; }, spec.vehicle);
    if (v === null) throw new Error('no ' + spec.vehicle + ' in the town');
    if (spec.driver) {
      // in the driver's seat first: a car nobody drives stands on its brakes (a jeep3 sent at
      // 30 km/h that way skids to a stop short of the wall); a driver touching nothing coasts
      const ok = await page.evaluate(async ({ v, walk }) => {
        const P = window.__play, R = window.__rec;
        const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
        // round what is parked: by the spec's waypoints ([forward, left] of the car), then in
        const p = P.pose(v), goals = walk.map((w) => R.place(p, [w[0], 0, w[1]])).concat([p]);
        for (const goal of goals) {
          for (let k = 0; k < 400; k++) {
            const m = P.me(); if (!m) return 'no me';
            const dx = goal[0] - m.feet[0], dz = goal[2] - m.feet[2];
            if (Math.hypot(dx, dz) < (goal === p ? 1.6 : 0.6)) break;
            if (k === 399) return 'stuck walking to ' + goal.slice(0, 3).map((x) => x.toFixed(1));
            P.setYaw(Math.atan2(-dx, -dz)); P.keys.add('KeyW');
            await sleep(30);
          }
          P.keys.delete('KeyW');
        }
        await sleep(300);
        P.press('KeyE');
        for (let k = 0; k < 40 && P.mode() !== 1; k++) await sleep(50);
        return P.mode() === 1 ? 'in' : 'mode ' + P.mode();
      }, { v, walk: spec.walk || [[-3.4, 0]] });
      console.log(`driver: ${ok} at ${serverTime().toFixed(1)} s server time`);
      if (ok !== 'in') throw new Error('could not get in: ' + ok);
    }
    const wait = (spec.event_at - spec.before) - serverTime();
    if (wait < 0) throw new Error(`too late: the page was ready ${(-wait).toFixed(1)} s after the capture should have begun`);
    await sleep(wait * 1000);
    await page.evaluate(({ v, cam }) => {
      const R = window.__rec, p0 = window.__play.pose(v);
      const from = R.place(p0, cam.from), at = R.place(p0, cam.at);
      R.smoothK = 0; R.cam = () => from.concat(at);
    }, { v, cam: spec.camera });
    await start();
    if (spec.label) await page.evaluate((t) => window.__rec.label(t), spec.label);
    await sleep((spec.event_at - serverTime()) * 1000);
    mark('event');
    await sleep(spec.after * 1000);
    if (spec.orbit) {
      // round the wreck, slowly, once it has stopped
      mark('orbit');
      await page.evaluate(({ v, o }) => {
        const R = window.__rec, s = performance.now();
        R.label(o.label || 'after: round the wreck');
        R.smoothK = 0.12;
        R.cam = () => {
          const p = window.__play.pose(v); if (!p || !p.length) return null;
          const k = Math.min(1, (performance.now() - s) / (o.secs * 1000));
          const a = (o.from_deg + (o.to_deg - o.from_deg) * k) * Math.PI / 180;
          const off = [Math.cos(a) * o.r, o.up, Math.sin(a) * o.r];
          const c = R.place(p, off);
          return c.concat([p[0], p[1] + 0.3, p[2]]);
        };
      }, { v, o: spec.orbit });
      await sleep(spec.orbit.secs * 1000 + 400);
    }
    await stop();
  } else if (spec.stage === 'spider') {
    // the player walks toward the spider until `stand` m from it and waits, facing it; it
    // hunts whoever is within 50 m
    const at = spec.spider_at; // from the server's log
    // (`parts_above`: only what stands that far over its ground, so legs it lost lying there
    // are not taken for it, D-57)
    const parts = await page.evaluate(({ at, above }) => {
      const ids = [];
      const n = window.__play.objs() * 3 + 2000;
      for (let id = 0; id < n; id++) {
        const p = window.__play.pose(id);
        if (p && p.length >= 3 && Math.hypot(p[0] - at[0], p[2] - at[2]) < 2.5 && p[1] < 2.5 && p[1] - at[1] > above) ids.push(id);
      }
      return ids;
    }, { at, above: spec.parts_above === undefined ? -1e9 : spec.parts_above });
    if (!parts.length) throw new Error('found no spider near ' + at);
    console.log(`spider: ${parts.length} bodies`);
    await page.evaluate(({ parts, spec }) => {
      const R = window.__rec, P = window.__play;
      R.spider = () => {
        let x = 0, y = 0, z = 0, n = 0;
        const ps = parts.map((id) => P.pose(id)).filter((p) => p && p.length >= 3);
        for (const p of ps) { x += p[0]; y += p[1]; z += p[2]; n++; }
        if (!n) return null;
        let c = [x / n, y / n, z / n];
        // (`cluster`: the middle of what lies within that far of it, found again three times,
        // so legs it lost, left where it stood, stop counting once it walks off them, D-57)
        for (let k = 0; spec.cluster && k < 3; k++) {
          let m = 0, cx = 0, cy = 0, cz = 0;
          for (const p of ps) if (Math.hypot(p[0] - c[0], p[2] - c[2]) < spec.cluster) { cx += p[0]; cy += p[1]; cz += p[2]; m++; }
          if (m) c = [cx / m, cy / m, cz / m];
        }
        return c;
      };
      R.me = () => { const m = P.me(); return m ? m.feet : null; };
      R.dist = () => { const s = R.spider(), m = R.me(); return s && m ? Math.hypot(s[0] - m[0], s[2] - m[2]) : 1e9; };
      // walk toward it until `stand` m off, then stand; always facing it
      const walk = () => {
        const s = R.spider(), m = R.me();
        if (s && m && P.mode() === 0) {
          P.setYaw(Math.atan2(-(s[0] - m[0]), -(s[2] - m[2])));
          P.look(spec.pitch === undefined ? -0.06 : spec.pitch);
          if (Math.hypot(s[0] - m[0], s[2] - m[2]) > spec.stand) P.keys.add('KeyW'); else P.keys.delete('KeyW');
        } else P.keys.delete('KeyW');
        requestAnimationFrame(walk);
      };
      requestAnimationFrame(walk);
      if (spec.view === 'chase') {
        // behind it and above, looking past it at you
        R.smoothK = 0.08;
        R.cam = () => {
          const s = R.spider(), m = R.me(); if (!s || !m) return null;
          let dx = s[0] - m[0], dz = s[2] - m[2]; const d = Math.hypot(dx, dz) || 1; dx /= d; dz /= d;
          const back = spec.back || 4.5, side = spec.side || 1.8;
          return [s[0] + dx * back - dz * side, s[1] + (spec.up || 2.2), s[2] + dz * back + dx * side, s[0] - dx * 2.5, s[1] + 0.2, s[2] - dz * 2.5];
        };
      } else if (spec.view === 'side') {
        // beside it, a little above, looking at its legs as it comes toward you
        R.smoothK = 0.06;
        R.cam = () => {
          const s = R.spider(), m = R.me(); if (!s || !m) return null;
          let dx = s[0] - m[0], dz = s[2] - m[2]; const d = Math.hypot(dx, dz) || 1; dx /= d; dz /= d;
          const side = spec.side || 6.5, back = spec.back || 1.0;
          return [s[0] - dz * side + dx * back, s[1] + (spec.up || 1.3), s[2] + dx * side + dz * back, s[0], s[1] - 0.2, s[2]];
        };
      } else {
        P.cam(null);
      }
    }, { parts, spec });
    // the hunt begins inside 50 m: film from a little before
    const t1 = Date.now();
    while (await page.evaluate(() => window.__rec.dist()) > (spec.begin || 52)) {
      if (Date.now() - t1 > 60000) throw new Error('never came within range');
      await sleep(100);
    }
    await start();
    if (spec.label) await page.evaluate((t) => window.__rec.label(t), spec.label);
    const t2 = Date.now();
    let bitten = null;
    while (Date.now() - t2 < spec.max * 1000) {
      const mode = await page.evaluate(() => window.__play.mode());
      if (mode === 3 && bitten === null) { bitten = (Date.now() - t2) / 1000; mark('event'); console.log(`bitten ${bitten.toFixed(1)} s into the film`); }
      if (bitten !== null && (Date.now() - t2) / 1000 > bitten + spec.after) break;
      await sleep(50);
    }
    await stop();
    marks.bitten = bitten;
    marks.measured = bitten !== null ? `bitten ${bitten.toFixed(1)} s after the film begins` : `it did not bite within ${spec.max} s`;
  } else if (spec.stage === 'zombie') {
    // the first of the horde (PLAY_HORDE picks its kind and walk, D-55) comes for you down
    // its street: you walk toward it until `stand` m off and wait, facing it; the camera
    // beside it (or behind it, `chase`) from when it is `begin` m off for `max` s, or until
    // it has been within reach of you for `after` s
    const at = spec.zombie_at; // from the server's log
    // (it has set off toward you while the page loaded: of the body parts within 8 m of where
    // it stood, the largest set each within 0.6 m of another: a limb it lost lies apart)
    const parts = await page.evaluate((at) => {
      const flesh = [];
      const n = window.__play.objs() * 3 + 2000;
      for (let id = 0; id < n; id++) {
        const p = window.__play.pose(id);
        if (!p || p.length < 3 || p[1] > 2.5) continue;
        const info = window.__play.objInfo(id);
        if (info && info.includes('"p"')) flesh.push([id, p]);
      }
      const close = (a, b) => Math.hypot(a[1][0] - b[1][0], a[1][1] - b[1][1], a[1][2] - b[1][2]) < 0.6;
      const here = flesh.filter((f) => Math.hypot(f[1][0] - at[0], f[1][2] - at[2]) < 8);
      const seen = new Set();
      let best = [];
      for (const f of here) {
        if (seen.has(f[0])) continue;
        const set = [f];
        seen.add(f[0]);
        for (let k = 0; k < set.length; k++) {
          for (const g of here) if (!seen.has(g[0]) && close(set[k], g)) { seen.add(g[0]); set.push(g); }
        }
        if (set.length > best.length) best = set;
      }
      return best.map((f) => f[0]);
    }, at);
    if (!parts.length) throw new Error('found no zombie near ' + at);
    console.log(`zombie: ${parts.length} parts`);
    await page.evaluate(({ parts, spec }) => {
      const R = window.__rec, P = window.__play;
      R.zombie = () => {
        let x = 0, y = 0, z = 0, n = 0;
        for (const id of parts) { const p = P.pose(id); if (p && p.length >= 3) { x += p[0]; y += p[1]; z += p[2]; n++; } }
        return n ? [x / n, y / n, z / n] : null;
      };
      R.me = () => { const m = P.me(); return m ? m.feet : null; };
      R.dist = () => { const s = R.zombie(), m = R.me(); return s && m ? Math.hypot(s[0] - m[0], s[2] - m[2]) : 1e9; };
      const walk = () => {
        const s = R.zombie(), m = R.me();
        if (s && m && P.mode() === 0) {
          P.setYaw(Math.atan2(-(s[0] - m[0]), -(s[2] - m[2])));
          P.look(spec.pitch === undefined ? -0.1 : spec.pitch);
          if (Math.hypot(s[0] - m[0], s[2] - m[2]) > (spec.stand || 0)) P.keys.add('KeyW'); else P.keys.delete('KeyW');
        } else P.keys.delete('KeyW');
        requestAnimationFrame(walk);
      };
      requestAnimationFrame(walk);
      R.smoothK = 0.06;
      if (spec.view === 'watch') {
        // from a place of its own (`eye`, x y z), turning to keep the zombie in view (D-108's
        // step: a camera beside it went behind the slab)
        R.cam = () => {
          const s = R.zombie(); if (!s) return null;
          return [spec.eye[0], spec.eye[1], spec.eye[2], s[0], s[1] - 0.2, s[2]];
        };
      } else if (spec.view === 'chase') {
        R.cam = () => {
          const s = R.zombie(), m = R.me(); if (!s || !m) return null;
          let dx = s[0] - m[0], dz = s[2] - m[2]; const d = Math.hypot(dx, dz) || 1; dx /= d; dz /= d;
          const back = spec.back || 3.0, side = spec.side || 1.2;
          return [s[0] + dx * back - dz * side, s[1] + (spec.up || 1.2), s[2] + dz * back + dx * side, s[0] - dx * 2.0, s[1] - 0.1, s[2] - dz * 2.0];
        };
      } else {
        // beside it, a little above its hips, looking at its legs as it comes toward you
        R.cam = () => {
          const s = R.zombie(), m = R.me(); if (!s || !m) return null;
          let dx = s[0] - m[0], dz = s[2] - m[2]; const d = Math.hypot(dx, dz) || 1; dx /= d; dz /= d;
          const side = spec.side || 3.2, back = spec.back || 0.6;
          return [s[0] - dz * side + dx * back, s[1] + (spec.up || 0.5), s[2] + dx * side + dz * back, s[0], s[1] - 0.2, s[2]];
        };
      }
    }, { parts, spec });
    const t1 = Date.now();
    while (await page.evaluate(() => window.__rec.dist()) > (spec.begin || 40)) {
      if (Date.now() - t1 > 90000) throw new Error('it never came within range');
      await sleep(100);
    }
    await start();
    console.log('filming from: you at ' + JSON.stringify(await page.evaluate(() => [window.__rec.me(), window.__rec.zombie()])));
    if (spec.label) await page.evaluate((t) => window.__rec.label(t), spec.label);
    const t2 = Date.now();
    let reached = null;
    let said = 0;
    while (Date.now() - t2 < spec.max * 1000) {
      const d = await page.evaluate(() => window.__rec.dist());
      if (Date.now() - t2 > said * 5000) { said++; console.log(`  ${((Date.now() - t2) / 1000).toFixed(0)} s: ${d.toFixed(1)} m from you, ` + JSON.stringify(await page.evaluate(() => [window.__rec.me(), window.__rec.zombie()].map((v) => v && v.map((x) => +x.toFixed(1)))))); }
      if (d < (spec.reach || 1.2) && reached === null) { reached = (Date.now() - t2) / 1000; mark('event'); console.log(`within reach ${reached.toFixed(1)} s into the film`); }
      if (reached !== null && (Date.now() - t2) / 1000 > reached + spec.after) break;
      await sleep(50);
    }
    await stop();
    marks.measured = reached !== null ? `within ${spec.reach || 1.2} m of you ${reached.toFixed(1)} s after the film begins` : `not within reach in ${spec.max} s`;
  } else if (spec.stage === 'headon') {
    // the lot's two v3 jeeps, set 14 m apart in its aisle off the first jeep3 bay and sent at
    // each other at `event_at` s (PLAY_BEAM_DEMO_MODE=headon): watched from beside the aisle
    const where = await page.evaluate((spec) => {
      const R = window.__rec, lot = window.__play.lot();
      const bay = lot && lot.bays.find((b) => b.model === 'jeep3');
      if (!bay) return null;
      const h = bay.heading * Math.PI / 180, f = [Math.sin(h), 0, Math.cos(h)], side = [f[2], 0, -f[0]];
      const c = [bay.at[0] + f[0] * 7.5, bay.at[1], bay.at[2] + f[2] * 7.5];
      R.hf = f; R.hside = side; R.hc = c;
      const cam = spec.camera;
      const from = [c[0] + f[0] * cam.out + side[0] * cam.along, c[1] + cam.up, c[2] + f[2] * cam.out + side[2] * cam.along];
      R.smoothK = 0; R.cam = () => from.concat([c[0], c[1] + 0.6, c[2]]);
      return c;
    }, spec);
    if (!where) throw new Error('no jeep3 bay in the lot');
    const wait = (spec.event_at - spec.before) - serverTime();
    if (wait < 0) throw new Error(`too late by ${(-wait).toFixed(1)} s`);
    await sleep(wait * 1000);
    await start();
    if (spec.label) await page.evaluate((t) => window.__rec.label(t), spec.label);
    await sleep((spec.event_at - serverTime()) * 1000);
    mark('event');
    await sleep(spec.after * 1000);
    if (spec.orbit) {
      mark('orbit');
      await page.evaluate((o) => {
        const R = window.__rec, P = window.__play, s0 = performance.now();
        R.label(o.label || 'after: round the wrecks');
        // round the middle of the two, as they lie now
        const ids = P.vehicles().filter((v) => v.model === 'jeep3').map((v) => v.chassis);
        const ps = ids.map((id) => P.pose(id)).filter((p) => p && p.length);
        const m = ps.length ? [0, 1, 2].map((j) => ps.reduce((a, p) => a + p[j], 0) / ps.length) : R.hc;
        R.smoothK = 0.12;
        R.cam = () => {
          const k = Math.min(1, (performance.now() - s0) / (o.secs * 1000));
          const a = (o.from_deg + (o.to_deg - o.from_deg) * k) * Math.PI / 180;
          const f = R.hf, sd = R.hside;
          return [m[0] + (f[0] * Math.cos(a) + sd[0] * Math.sin(a)) * o.r, m[1] + o.up, m[2] + (f[2] * Math.cos(a) + sd[2] * Math.sin(a)) * o.r, m[0], m[1] + 0.3, m[2]];
        };
      }, spec.orbit);
      await sleep(spec.orbit.secs * 1000 + 400);
    }
    await stop();
  } else if (spec.stage === 'tour') {
    // the car lot: from the street, then along its bays (each car and its painted spot), then its
    // crash yard; the camera eases from one stop to the next and holds
    const n = await page.evaluate((spec) => {
      const R = window.__rec, lot = window.__play.lot(); // (the lot the server sent)
      if (!lot || !lot.bays || !lot.bays.length) return 0;
      const keys = [];
      let t = 0;
      const xs = lot.bays.map((b) => b.at[0]), zs = lot.bays.map((b) => b.at[2]);
      const cx = (Math.min(...xs) + Math.max(...xs)) / 2, cz = (Math.min(...zs) + Math.max(...zs)) / 2;
      const x0 = Math.min(...xs);
      keys.push({ t, from: [x0 - 14, 6.5, cz + 9], at: [cx, 0.5, cz] }); t += spec.open || 3.5;
      keys.push({ t, from: [x0 - 14, 6.5, cz + 9], at: [cx, 0.5, cz] });
      for (const b of lot.bays) {
        const h = b.heading * Math.PI / 180, f = [Math.sin(h), Math.cos(h)];
        const side = [b.spot[0] - b.at[0], b.spot[2] - b.at[2]];
        const from = [b.at[0] + f[0] * 6.2 + side[0] * 0.35, 1.9, b.at[2] + f[1] * 6.2 + side[1] * 0.35];
        const at = [b.at[0] * 0.55 + b.spot[0] * 0.45, 0.95, b.at[2] * 0.55 + b.spot[2] * 0.45];
        t += spec.move || 1.4; keys.push({ t, from, at });
        t += spec.hold || 2.4; keys.push({ t, from, at });
      }
      if (lot.wall) {
        const w = lot.wall, wx = (w[0] + w[2]) / 2, wz = (w[1] + w[3]) / 2;
        const from = [wx - 11, 3.2, wz + (cz > wz ? 6 : -6)];
        t += (spec.move || 1.4) * 1.5; keys.push({ t, from, at: [wx, 0.8, wz] });
        t += 3; keys.push({ t, from, at: [wx, 0.8, wz] });
      }
      const ease = (k) => k * k * (3 - 2 * k);
      const s0 = performance.now();
      R.smoothK = 0;
      R.end = t;
      R.cam = () => {
        const now = (performance.now() - s0) / 1000;
        let i = 0;
        while (i < keys.length - 2 && keys[i + 1].t <= now) i++;
        const a = keys[i], b = keys[i + 1] || a;
        const k = b.t > a.t ? ease(Math.min(1, Math.max(0, (now - a.t) / (b.t - a.t)))) : 1;
        const mix = (p, q) => p.map((v, j) => v + (q[j] - v) * k);
        return mix(a.from, b.from).concat(mix(a.at, b.at));
      };
      return keys.length;
    }, spec);
    if (!n) throw new Error('no car lot in this town');
    await start();
    if (spec.label) await page.evaluate((t) => window.__rec.label(t), spec.label);
    const end = await page.evaluate(() => window.__rec.end);
    await sleep(end * 1000 + 300);
    await stop();
  } else {
    throw new Error('no staging called ' + spec.stage);
  }
  await browser.close();

  // ---- the video: each frame for as long as it was on screen --------------------------------
  if (shots.length < 10) throw new Error('only ' + shots.length + ' frames');
  const span = shots[shots.length - 1].t - shots[0].t;
  const fps = (shots.length - 1) / span;
  const list = shots.map((s, i) => `file '${s.file}'\nduration ${((shots[i + 1] ? shots[i + 1].t : s.t + 1 / 30) - s.t).toFixed(5)}`).join('\n') + `\nfile '${shots[shots.length - 1].file}'\n`;
  fs.writeFileSync(path.join(frames, 'list.txt'), list);
  const mp4 = path.join(outDir, spec.id + '.mp4'), jpg = path.join(outDir, spec.id + '.jpg');
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'concat', '-safe', '0', '-i', path.join(frames, 'list.txt'),
    '-vf', `fps=30,scale=${W}:${H}:flags=lanczos,format=yuv420p`, '-c:v', 'libx264', '-preset', 'slow', '-crf', String(spec.crf || 26),
    '-profile:v', 'high', '-level', '4.0', '-movflags', '+faststart', '-an', mp4]);
  const posterAt = Math.max(0, Math.min(span - 0.1, (marks.event || 0) + (spec.poster_after === undefined ? 0.8 : spec.poster_after)));
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-ss', posterAt.toFixed(2), '-i', mp4, '-frames:v', '1', '-vf', 'scale=960:-2', '-q:v', '4', jpg]);
  const result = { id: spec.id, secs: +span.toFixed(2), frames: shots.length, fps_captured: +fps.toFixed(1), bytes: fs.statSync(mp4).size, marks };
  fs.writeFileSync(path.join(outDir, spec.id + '.result.json'), JSON.stringify(result, null, 1));
  fs.rmSync(frames, { recursive: true, force: true });
  console.log(JSON.stringify(result));
})().catch((e) => { console.error('record failed:', e.message); process.exit(1); });
