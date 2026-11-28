// D-172's pictures, first person: the bare hands walking and running, a punch at a zombie, a dead
// body grabbed by its arm and dragged, and a car's door opened by E and got into by E again.
//   node train/runs/hands/film.js PORT OUTDIR SCENE
// SCENE is walk, punch, drag or door; the server runs with PLAY_HANDS_DEMO set for it (`scenes.sh`),
// PLAY_HORDE=-, PLAY_SPIDERS=0, PLAY_START where the page's player stands (facing -z). The page joins
// as 'film' and films its own eye as OUTDIR/f*.png with times.txt (for mp4.sh). Prints what it did
// and what the server's snapshot said of the hands (the act: 9 and 10 a punch, 11 the grab by its
// point, 12 getting in).
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, scene] = process.argv;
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
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
  const P = (f, a) => page.evaluate(f, a);
  const me = () => P(() => { const m = window.__play.me(); return m && { feet: m.feet, mode: m.mode, act: m.act & 15, phase: m.phase, held: m.held, kmh: m.kmh, tool: m.tool }; });
  const key = (code, down) => P(([c, d]) => window.dispatchEvent(new KeyboardEvent(d ? 'keydown' : 'keyup', { code: c })), [code, down]);
  // (the demo is set up two seconds after the first join)
  await sleep(3500);
  let n = 0;
  const t0 = Date.now();
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const log = [];
  const frame = async () => {
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    n++;
  };
  const film = async (ms, each) => { const end = Date.now() + ms; while (Date.now() < end) { if (each) await each(); await frame(); } };
  const note = async (what) => { const m = await me(); const line = `${((Date.now() - t0) / 1000).toFixed(2)} s ${what}: ${JSON.stringify(m)}`; log.push(line); console.log(line); };
  const start = (await me()).feet;
  await P(() => window.__play.setView(0, -0.12));
  if (scene === 'walk') {
    await film(1200);
    await note('standing');
    await key('KeyW', true);
    await film(3000);
    await note('walking');
    // (the run, D-190: W let go and tapped, then held again)
    await key('KeyW', false);
    await key('KeyW', true);
    await key('KeyW', false);
    await key('KeyW', true);
    await film(3000);
    await note('running');
    await key('KeyW', false);
    await film(1500);
    await note('stopped');
  } else if (scene === 'punch') {
    // the zombie coming: look at its chest, punch when it is within reach, again as it comes on
    // (the nearest drawn body part not your own: yours are within half a metre of your feet)
    const zombie = () => P(() => { const me = window.__play.me(); let best = 1e9; for (const o of window.__play.zombiePartsList()) { const d = Math.hypot(o.x - me.feet[0], o.z - me.feet[2]); if (d > 0.45 && d < 12) best = Math.min(best, d); } return best; });
    // (wait for it: made 7 m ahead ten seconds after you joined)
    for (let i = 0; i < 300; i++) { const d = await zombie(); if (d < 8) break; await sleep(100); }
    await note(`the zombie ${(await zombie()).toFixed(2)} m off`);
    let punched = 0, last = 0, aimedOnce = false;
    await film(9000, async () => {
      const d = await zombie();
      // (looking at its chest: the middle of its parts not your own between 1 and 1.5 m up)
      const aimed = await P(() => { const me = window.__play.me(); const ps = window.__play.zombiePartsList().filter((o) => ((d) => d > 0.45 && d < 3.5)(Math.hypot(o.x - me.feet[0], o.z - me.feet[2])) && o.y > me.feet[1] + 0.9 && o.y < me.feet[1] + 1.5); if (!ps.length) return null; const m = [0, 1, 2].map((i) => ps.reduce((a, o) => a + [o.x, o.y, o.z][i], 0) / ps.length); return [m, window.__play.lookAt(m)]; });
      if (!aimedOnce && aimed) { aimedOnce = true; console.log('aimed', JSON.stringify(aimed)); }
      if (d < 0.95 && Date.now() - last > 380 && punched < 8) {
        await P(() => window.__play.click());
        last = Date.now();
        punched++;
        await note(`punch ${punched} at ${d.toFixed(2)} m`);
      }
    });
  } else if (scene === 'holdjab' || scene === 'yeet' || scene === 'wandyeet') {
    // the zombie coming, as for the punch: held by the left hand and jabbed by the right
    // (D-172's addition); taken in both hands and thrown as one lets go; or the gravity wand's grab
    // and its fling, for comparison
    const zombie = () => P(() => { const me = window.__play.me(); let best = 1e9; for (const o of window.__play.zombiePartsList()) { const d = Math.hypot(o.x - me.feet[0], o.z - me.feet[2]); if (d > 0.45 && d < 12) best = Math.min(best, d); } return best; });
    const aimChest = () => P(() => { const me = window.__play.me(); const ps = window.__play.zombiePartsList().filter((o) => ((d) => d > 0.45 && d < 3.5)(Math.hypot(o.x - me.feet[0], o.z - me.feet[2])) && o.y > me.feet[1] + 0.8 && o.y < me.feet[1] + 1.5); if (!ps.length) return null; const m = [0, 1, 2].map((i) => ps.reduce((a, o) => a + [o.x, o.y, o.z][i], 0) / ps.length); return window.__play.lookAt(m); });
    if (scene === 'wandyeet') await P(() => window.__play.slot(3));
    for (let i = 0; i < 300; i++) { const d = await zombie(); if (d < 8) break; await sleep(100); }
    await note(`the zombie ${(await zombie()).toFixed(2)} m off`);
    const near = scene === 'wandyeet' ? 2.6 : 1.3;
    let step = 0, at = 0, jabs = 0;
    await film(scene === 'holdjab' ? 9000 : 8000, async () => {
      const d = await zombie(), now = Date.now();
      if (step < 2) await aimChest();
      if (step === 0 && d < near) { await P(() => window.__play.hold(true)); step = 1; at = now; await note(`held, ${d.toFixed(2)} m`); }
      else if (scene === 'holdjab' && step === 1 && now - at > 500 && jabs < 6 && now - at > 500 + jabs * 420) { await P(() => window.__play.rclick()); jabs++; await note(`right jab ${jabs}`); if (jabs === 6) { step = 2; at = now; } }
      else if (scene === 'holdjab' && step === 2 && now - at > 900) { await P(() => window.__play.hold(false)); step = 3; await note('let go'); }
      else if (scene === 'yeet' && step === 1 && now - at > 400) { await P(() => window.__play.rhold(true)); step = 2; at = now; await note('both hands'); }
      else if (scene === 'yeet' && step === 2 && now - at > 900) { await P(() => window.__play.hold(false)); step = 3; at = now; await note('the left let go: thrown'); }
      else if (scene === 'yeet' && step === 3 && now - at > 150) { await P(() => window.__play.rhold(false)); step = 4; }
      else if (scene === 'wandyeet' && step === 1 && now - at > 900) { await P(() => window.__play.throw()); step = 2; at = now; await note('the wand flung it'); }
      else if (scene === 'wandyeet' && step === 2 && now - at > 200) { await P(() => window.__play.hold(false)); step = 3; }
    });
  } else if (scene === 'pullout') {
    // a player of the server's own at the wheel of the sedan beside you: E opens its door; the left
    // hand takes the driver by the arm on the wheel, through the opening; stepping back pulls them
    // out (D-172, its addition: "you should be able to pull people out of cars with just your hands")
    await P(() => window.__play.setView(-Math.PI / 2 - 0.25, -0.35));
    await film(1200);
    await P(() => window.__play.press('KeyE'));
    await note('E: the door');
    await film(1300);
    const arm = () => P(() => { const me = window.__play.me(); const d = window.__play.players().find((q) => q.id !== me.id && q.mode === 1); return d ? window.__play.part(d.id, 'forearm_l') : null; });
    const a = await arm();
    if (a) await P((x) => window.__play.lookAt(x), a);
    await film(400);
    await P(() => window.__play.hold(true));
    await film(500);
    await note('took hold');
    await key('KeyS', true);
    await film(1600);
    await key('KeyS', false);
    await note('pulled');
    await film(600);
    await P(() => window.__play.hold(false));
    await film(1500);
    await note('let go');
  } else if (scene === 'cyberpull') {
    // a player of the server's own at the wheel of the cyber truck beside you, a little behind its
    // left doorway: the door shut, E opens it on its hinge; the left hand reaches in through the
    // doorway, takes the driver by the middle, and stepping back pulls him out (D-172's addition:
    // the hull's doorways, its door the only thing closing each)
    const driver = () => P(() => { const me = window.__play.me(); const d = window.__play.players().find((q) => q.id !== me.id && q.mode === 1); return d ? window.__play.part(d.id, 'abdomen') : null; });
    const d0 = await driver();
    if (d0) await P((x) => window.__play.lookAt(x), d0);
    await film(1500);
    await note('the door shut');
    await P(() => window.__play.press('KeyE'));
    await note('E: the door');
    await film(1500);
    const d1 = await driver();
    if (d1) await P((x) => window.__play.lookAt(x), d1);
    await film(400);
    await P(() => window.__play.hold(true));
    await film(600);
    await note('took hold');
    await key('KeyS', true);
    await film(1800);
    await key('KeyS', false);
    await note('pulled');
    await film(600);
    await P(() => window.__play.hold(false));
    await film(1500);
    await note('let go');
  } else if (scene === 'drag') {
    // the dead body 1.8 m ahead: look down at its arm, hold, walk backwards looking at it
    await P(() => window.__play.setView(0, -0.75));
    await film(1500);
    await P(() => window.__play.hold(true));
    await film(600);
    await note('took hold');
    await key('KeyS', true);
    await film(3500);
    await note('dragged');
    await key('KeyS', false);
    await film(800);
    await P(() => window.__play.hold(false));
    await film(1200);
    await note('let go');
  } else if (scene === 'door') {
    // the sedan beside you, its driver's door at your right hand: look at the door, E, E again
    await P(() => window.__play.setView(-Math.PI / 2 - 0.25, -0.35));
    await film(1500);
    await note('at the door');
    await P(() => window.__play.press('KeyE'));
    await note('E: the door');
    await film(1600);
    await P(() => window.__play.setView(-Math.PI / 2 - 0.1, -0.3));
    await P(() => window.__play.press('KeyE'));
    await note('E: in');
    await film(450, async () => {});
    await note('getting in');
    await film(2600);
    await note('in');
  }
  console.log(JSON.stringify({ frames: n, errs, start }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
