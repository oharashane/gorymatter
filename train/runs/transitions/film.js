// D-193's pictures: getting into the sedan by its door and out again, and onto the motorbike and off
// it, filmed at once first person by the player who does it (A) and from outside by a second player
// standing by (O, the page's camera placed beside the vehicle, close up).
//   node train/runs/transitions/film.js PORT OUTDIR car|bike
// The server runs with PLAY_TRANSIT_DEMO=car or bike (`scenes.sh`), PLAY_HORDE=-, PLAY_SPIDERS=0 and
// PLAY_START where A stands. A joins as 'film', O as 'watcher'; frames go to OUTDIR/{a,o}/f*.png with
// times.txt (for mp4.sh), the in and the out (or on and off) each their own run of frames.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, scene] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
// the hospital's stairwell's turns on the ground, up from the first corridor to the roof (the game's
// `Hospital::stairs`, moved by its `MOVED`, with each flight's foot between, and each turn's height:
// a turn counts as reached only at its own height, as one landing is over another)
const STAIRS = [[27.85, 160.9, 0.15], [27.85, 159.2, 0.15], [27.9, 158.05, 0.15], [27.0, 158.05, 0.15], [22.8, 158.05, 2.68], [22.8, 156.65, 2.68], [23.7, 156.65, 2.68], [27.9, 156.65, 5.22], [27.9, 158.05, 5.22], [27.0, 158.05, 5.22], [22.8, 158.05, 7.75], [22.8, 156.65, 7.75], [23.7, 156.65, 7.75], [27.9, 156.65, 10.1], [27.9, 158.8, 10.1], [27.9, 160.1, 10.1]];
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const open = async (name) => {
    const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
    await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); } catch (e) {} }, name);
    page.on('pageerror', (e) => console.log(`${name} page error: ${e.message}`));
    await page.goto(`http://127.0.0.1:${port}/`);
    await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
    await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
    return page;
  };
  const A = await open('film');
  const O = await open('watcher');
  const PA = (f, a) => A.evaluate(f, a);
  const PO = (f, a) => O.evaluate(f, a);
  const me = () => PA(() => { const m = window.__play.me(); return m && { id: m.id, feet: m.feet, mode: m.mode, act: m.act & 15, phase: +(m.aim ? m.aim.phase : m.phase).toFixed(2) }; });
  // (the demo's vehicle, made two seconds after the first join)
  await sleep(4000);
  if (scene === 'stairs') {
    // (the hospital's stairwell, D-193's round two: A walks from the first corridor up its four
    // flights to the roof and back down, the page's own keys steering by each turn's place as play's
    // `the_hospitals_stairs_and_its_button_to_the_pits` does; O watches from inside the shaft by its
    // front landings, then from the roof by the stair house's door)
    const way = STAIRS;
    const dirs = {};
    for (const who of ['a', 'o']) { const d = path.join(out, 'stairs', who); fs.rmSync(d, { recursive: true, force: true }); fs.mkdirSync(d, { recursive: true }); fs.writeFileSync(path.join(d, 'times.txt'), ''); dirs[who] = { d, n: 0 }; }
    const t0 = Date.now();
    const shot = async () => { const t = ((Date.now() - t0) / 1000).toFixed(3); for (const [who, page] of [['a', A], ['o', O]]) { const x = dirs[who]; await page.screenshot({ path: path.join(x.d, `f${String(x.n).padStart(4, '0')}.png`) }); fs.appendFileSync(path.join(x.d, 'times.txt'), `${x.n} ${t}\n`); x.n++; } };
    const inside = async () => PO(() => window.__play.cam([22.75, 6.0, 156.95, 27.6, 2.4, 157.7]));
    const roof = async () => PO(() => window.__play.cam([24.0, 12.6, 163.5, 27.9, 10.6, 158.8]));
    // (steered in the page every frame, as play's walk_marks steers every tick; filmed meanwhile)
    const walk = async (marks) => {
      await PA((marks) => {
        window.__walkDone = false;
        let m = 0;
        window.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyW' }));
        const step = () => {
          const me = window.__play.me();
          if (me && m < marks.length) {
            const [x, z, y] = marks[m], dx = x - me.feet[0], dz = z - me.feet[2];
            if (Math.hypot(dx, dz) < 0.5 && Math.abs(y - me.feet[1]) < 0.7) m++;
            else window.__play.setView(Math.atan2(-dx, -dz), -0.1);
          }
          if (m >= marks.length) { window.dispatchEvent(new KeyboardEvent('keyup', { code: 'KeyW' })); window.__walkDone = true; return; }
          requestAnimationFrame(step);
        };
        requestAnimationFrame(step);
      }, marks);
      const end = Date.now() + 40000;
      while (Date.now() < end) {
        const m = await me();
        if (m && (m.feet[1] > 8.5) !== onRoof) { onRoof = m.feet[1] > 8.5; if (onRoof) await roof(); else await inside(); }
        await shot();
        if (dirs.a.n % 15 === 0) console.log(`stairs: frame ${dirs.a.n} ${JSON.stringify(m && m.feet.map((u) => +u.toFixed(2)))} view ${JSON.stringify(await PA(() => window.__play.view().map((u) => +u.toFixed(2))))}`);
        if (await PA(() => window.__walkDone)) break;
      }
      await PA(() => window.dispatchEvent(new KeyboardEvent('keyup', { code: 'KeyW' })));
    };
    let onRoof = false;
    await inside();
    for (let i = 0; i < 4; i++) await shot();
    await walk(way);
    console.log(`stairs: up, at ${JSON.stringify(await me())}`);
    for (let i = 0; i < 6; i++) await shot();
    await walk(way.slice().reverse());
    console.log(`stairs: down, at ${JSON.stringify(await me())}, ${dirs.a.n} frames`);
    await browser.close();
    return;
  }
  if (scene === 'zap') {
    // (the zap ten seconds after the first join: O watches from 6 m off, both ends in sight)
    const at = (await me()).feet;
    await PO((a) => window.__play.cam([a[0] + 4, a[1] + 2.6, a[2] + 4.5, a[0] + 4, a[1] + 0.4, a[2] - 3]), at);
    const dirs = {};
    for (const who of ['a', 'o']) { const d = path.join(out, 'zap', who); fs.rmSync(d, { recursive: true, force: true }); fs.mkdirSync(d, { recursive: true }); fs.writeFileSync(path.join(d, 'times.txt'), ''); dirs[who] = { d, n: 0 }; }
    const t0 = Date.now();
    let seen = false, after = 0;
    while (Date.now() - t0 < 14000) {
      const m = await me();
      if (m && m.act === 13) seen = true;
      if (seen && m && m.act !== 13 && !after) after = Date.now();
      if (after && Date.now() - after > 1500) break;
      const t = ((Date.now() - t0) / 1000).toFixed(3);
      for (const [who, page] of [['a', A], ['o', O]]) { const x = dirs[who]; await page.screenshot({ path: path.join(x.d, `f${String(x.n).padStart(4, '0')}.png`) }); fs.appendFileSync(path.join(x.d, 'times.txt'), `${x.n} ${t}\n`); x.n++; }
    }
    console.log(`zap: seen ${seen}, ${dirs.a.n} frames: ${JSON.stringify(await me())}`);
    await browser.close();
    return;
  }
  const model = scene === 'bike' || scene === 'bikelift' ? 'motorbike' : 'sedan';
  const vehOf = (P) => P((m) => {
    const p = window.__play, me = p.players().find((q) => q.id === p.you()) || p.players()[0];
    let best = null;
    p.vehicles().forEach((v, i) => {
      if (!v || v.model !== m) return;
      const c = p.drawnPose(v.chassis);
      if (!c) return;
      const f = me ? me.feet : [c[0], c[1], c[2]];
      const d = Math.hypot(c[0] - f[0], c[2] - f[2]);
      if (!best || d < best.d) best = { i, d };
    });
    return best ? best.i : null;
  }, model);
  const slot = await vehOf(PA);
  if (slot === null) { console.log('no vehicle near'); await browser.close(); return; }
  // a point in the vehicle's frame (x its left, y up, z its nose) in the world, on a page
  const world = (P, l) => P(([s, l]) => {
    const p = window.__play, c = p.drawnPose(p.vehicles()[s].chassis);
    if (!c) return null;
    const [x, y, z, w] = c.slice(3);
    const ix = w * l[0] + y * l[2] - z * l[1], iy = w * l[1] + z * l[0] - x * l[2], iz = w * l[2] + x * l[1] - y * l[0], iw = -x * l[0] - y * l[1] - z * l[2];
    return [c[0] + ix * w + iw * -x + iy * -z - iz * -y, c[1] + iy * w + iw * -y + iz * -x - ix * -z, c[2] + iz * w + iw * -z + ix * -y - iy * -x];
  }, [slot, l]);
  // O's camera: close beside the vehicle's left, looking at the doorway or the saddle
  const bikeish = scene === 'bike' || scene === 'bikelift';
  const camFrom = bikeish ? [2.8, 1.3, -1.6] : [3.0, 1.6, -2.2];
  const camAt = bikeish ? [0.3, 0.6, -0.1] : [0.7, 0.8, 0.1];
  const placeCam = async () => {
    if (scene === 'bikelift') {
      // (the bike lies on its side: the camera off its middle in the world's frame)
      const c = await world(PO, [0, 0, 0]);
      if (c) await PO((c) => window.__play.cam([c[0] - 2.6, c[1] + 1.3, c[2] + 2.6, c[0] - 0.3, c[1] + 0.2, c[2]]), c);
      return;
    }
    const f = await world(PO, camFrom), t = await world(PO, camAt);
    if (f && t) await PO(([f, t]) => window.__play.cam([f[0], f[1], f[2], t[0], t[1], t[2]]), [f, t]);
  };
  await placeCam();
  // the frames: A's eye and O's view, each its own folder
  const dirs = {};
  const begin = (name) => {
    for (const who of ['a', 'o']) {
      const d = path.join(out, name, who);
      fs.rmSync(d, { recursive: true, force: true });
      fs.mkdirSync(d, { recursive: true });
      fs.writeFileSync(path.join(d, 'times.txt'), '');
      dirs[who] = { d, n: 0 };
    }
    dirs.t0 = Date.now();
  };
  const frame = async () => {
    const t = ((Date.now() - dirs.t0) / 1000).toFixed(3);
    for (const [who, page] of [['a', A], ['o', O]]) {
      const x = dirs[who];
      await page.screenshot({ path: path.join(x.d, `f${String(x.n).padStart(4, '0')}.png`) });
      fs.appendFileSync(path.join(x.d, 'times.txt'), `${x.n} ${t}\n`);
      x.n++;
    }
  };
  const film = async (ms, each) => { const end = Date.now() + ms; while (Date.now() < end) { if (each) await each(); await frame(); } };
  const note = async (what) => console.log(`${((Date.now() - dirs.t0) / 1000).toFixed(2)} s ${what}: ${JSON.stringify(await me())}`);
  // until A's move is over (its act no longer 12 or 13) and `mode`, at most `ms`, filming
  const filmMove = async (mode, ms) => {
    let seen = false, done = 0;
    await film(ms, async () => {
      const m = await me();
      if (m && (m.act === 12 || m.act === 13)) seen = true;
      if (m && seen && m.act !== 12 && m.act !== 13 && m.mode === mode && !done) { done = Date.now(); await note('done'); }
      if (done && Date.now() - done > 1200) throw new Error('stop');
    }).catch((e) => { if (e.message !== 'stop') throw e; });
    return seen;
  };
  if (scene === 'car') {
    begin('carin');
    // A looks at the driver's door, E opens it, E again gets in
    const door = await world(PA, [0.95, 0.35, -0.1]);
    await PA((d) => window.__play.lookAt(d), door);
    await film(800);
    await PA(() => window.__play.press('KeyE'));
    await note('E: the door opens');
    await film(1300);
    await PA((d) => window.__play.lookAt(d), door);
    await PA(() => window.__play.press('KeyE'));
    await note('E again: in');
    const inSeen = await filmMove(1, 6000);
    console.log(`carin: the move seen ${inSeen}`);
    await sleep(800);
    begin('carout');
    // out by E looking at the door (left of the nose)
    await PA(() => window.__play.lookIn(1.2, 0));
    await film(500);
    await PA(() => window.__play.press('KeyE'));
    await note('E at the door: out');
    const outSeen = await filmMove(0, 6000);
    console.log(`carout: the move seen ${outSeen}`);
  } else {
    begin('bikeon');
    const saddle = await world(PA, [0, 0.35, 0]);
    await PA((d) => window.__play.lookAt(d), saddle);
    await film(800);
    await PA(() => window.__play.press('KeyE'));
    await note('E: on');
    const onSeen = await filmMove(1, 7000);
    console.log(`bikeon: the move seen ${onSeen}`);
    await sleep(800);
    begin('bikeoff');
    await PA(() => window.__play.lookIn(1.2, 0));
    await film(500);
    await PA(() => window.__play.press('KeyE'));
    await note('E looking left: off');
    const offSeen = await filmMove(0, 5000);
    console.log(`bikeoff: the move seen ${offSeen}`);
  }
  await browser.close();
})();
