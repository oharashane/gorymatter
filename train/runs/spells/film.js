// D-177's pictures, first person: the spell list on 6, a crate spawned, a sedan spawned, a parked
// car despawned.
//   node train/runs/spells/film.js PORT OUTDIR SCENE
// SCENE is list, crate, sedan or despawn; the server runs with PLAY_WAND=1 (the page's player holds
// the wand), PLAY_HORDE=-, PLAY_SPIDERS=0, PLAY_START where the page's player stands (`scenes.sh`).
// The page joins as 'film', picks 6 and films its own eye as OUTDIR/f*.png with times.txt (for
// mp4.sh), a still or two as OUTDIR/*.png. Prints what it did and what the server said (the spell
// list's state, the events, the vehicles near).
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
  const me = () => P(() => { const m = window.__play.me(); return m && { feet: m.feet, mode: m.mode, tool: m.tool }; });
  const key = (code) => P((c) => { window.dispatchEvent(new KeyboardEvent('keydown', { code: c })); window.dispatchEvent(new KeyboardEvent('keyup', { code: c })); }, code);
  await sleep(2500);
  let n = 0;
  const t0 = Date.now();
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const frame = async () => {
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    n++;
  };
  const film = async (ms) => { const end = Date.now() + ms; while (Date.now() < end) await frame(); };
  const shot = async (name) => { await page.screenshot({ path: path.join(out, name) }); console.log('shot', name); };
  const note = async (what) => { const m = await me(); const s = await P(() => window.__play.spells()); console.log(`${((Date.now() - t0) / 1000).toFixed(2)} s ${what}: tool ${m && m.tool}, ${JSON.stringify(s)}`); };
  const start = (await me()).feet;
  // 6: the spell wand, the list up
  await key('Digit6');
  await P(() => window.__play.setView(0, -0.18));
  await sleep(600);
  await note('6 picked');
  const evs0 = await P(() => Object.assign({}, window.__play.ev()));
  const evs = async () => { const e = await P(() => window.__play.ev()); const d = {}; for (const k of ['spell', 'spawned', 'vanished', 'came_back', 'spell_fizzle']) d[k] = (e[k] || 0) - (evs0[k] || 0); return d; };
  if (scene === 'list') {
    await film(1200);
    await shot('list-spawn.png');
    // the wheel: what to spawn, a row at a time down to the sofa, then the sedan
    for (const f of ['debris', 'drum', 'pallet', 'roof-box', 'shelf', 'sofa']) { await P((x) => window.__play.spawnPick(x), f); await film(350); }
    await shot('list-sofa.png');
    for (const f of ['bus', 'cyber', 'sedan']) { await P((x) => window.__play.spawnPick(x), f); await film(350); }
    await film(600);
    await shot('list-sedan.png');
    // 6 again: despawn
    await key('Digit6');
    await film(1200);
    await note('6 again');
    await shot('list-despawn.png');
    // 6 again: spawn (dark magic and fire are not ready)
    await key('Digit6');
    await film(800);
    await note('6 again');
    // and it fades
    await film(6500);
    await shot('list-faded.png');
  } else if (scene === 'crate' || scene === 'sedan') {
    const file = scene;
    const ahead = scene === 'crate' ? 6 : 11;
    await P((f) => window.__play.spawnPick(f), file);
    // looking at the ground ahead (the view faces -z)
    const spot = [start[0], start[1], start[2] - ahead];
    await P((a) => window.__play.lookAt(a), spot);
    await film(1200);
    await note('picked');
    await P(() => window.__play.click());
    await film(500);
    await shot(`${scene}-puff.png`);
    await film(2500);
    await note('cast');
    await shot(`${scene}-made.png`);
    // a look at it from the side
    await P((c) => window.__play.cam(c), [spot[0] + (scene === 'crate' ? 3.5 : 6.5), 2.2, spot[2] + (scene === 'crate' ? 3 : 5), spot[0], 0.6, spot[2]]);
    await sleep(700);
    await shot(`${scene}-side.png`);
    await P(() => window.__play.cam(null));
  } else if (scene === 'despawn') {
    // the nearest parked vehicle ahead within 25 m (the town's, not one a spell made)
    const near = await P((st) => {
      const vs = window.__play.vehicles();
      const out = [];
      vs.forEach((v, slot) => { const p = v && v.chassis != null ? window.__play.objAt(v.chassis) : null; if (p) out.push({ slot, model: v.model, at: p.slice(0, 3), d: Math.hypot(p[0] - st[0], p[2] - st[2]) }); });
      out.sort((a, b) => a.d - b.d);
      return out.slice(0, 6);
    }, start);
    console.log('vehicles near', JSON.stringify(near));
    const car = near.find((v) => v.d < 30 && v.d > 3 && !['ebike', 'motorbike', 'cab'].includes(v.model));
    if (!car) throw new Error('no parked car near the start');
    await key('Digit6'); // despawn
    await P((a) => window.__play.lookAt(a), [car.at[0], car.at[1] + 0.1, car.at[2]]);
    await film(1500);
    await note(`looking at the ${car.model} in slot ${car.slot}`);
    await shot('despawn-before.png');
    await P(() => window.__play.click());
    await film(450);
    await shot('despawn-puff.png');
    await film(2500);
    await note('cast');
    await shot('despawn-after.png');
    const still = await P((c) => { const v = window.__play.vehicles()[c.slot]; return v && v.chassis != null && window.__play.objAt(v.chassis) !== null; }, car);
    console.log('the car still drawn:', still);
  }
  console.log(JSON.stringify({ scene, events: await evs(), frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
