// D-174's pictures: one gun carried, in sight. Two headless Chromium pages on a server of this build
// (`scenes.sh`): alpha, the one seen, joins first; film, the camera, joins second and films alpha
// from a camera of its own placed about alpha (the page's `cam`), so what is drawn is what any other
// player's page draws of alpha.
//   node train/runs/onegun/film.js PORT OUTDIR SCENE
// SCENE: back (the rifle on the back and the wand on the belt, the hands out), holster (the pistol
// in its holster), shotgun (the shotgun on the back, the gravity wand in hand), rack (at the range's
// rack with the pistol: E on the rifle, the pistol falls, the rifle in hand; 1, the rifle onto the
// back). The server runs with PLAY_WAND=1, PLAY_GUNS (the scene's gun), PLAY_START "alpha;film".
// Stills OUTDIR/*.png; for rack also OUTDIR/f*.png and times.txt (for mp4.sh). Prints what the film
// page draws alpha wearing (`__worn`) and what the server says alpha wears.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, scene] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const errs = [];
  const open = async (name) => {
    const ctx = await browser.newContext({ viewport: { width: 1280, height: 720 } });
    const page = await ctx.newPage();
    await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); } catch (e) { /* none kept */ } document.cookie = `gm-name=${n}; path=/; max-age=86400; SameSite=Lax`; }, name);
    page.on('pageerror', (e) => errs.push(`${name}: ${e.message}`));
    await page.goto(`http://127.0.0.1:${port}/`);
    await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
    await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
    return page;
  };
  const alpha = await open('alpha');
  const film = await open('film');
  const A = (f, a) => alpha.evaluate(f, a);
  const F = (f, a) => film.evaluate(f, a);
  const aid = await A(() => window.__play.you());
  const alphaAt = () => F((id) => { const q = window.__play.players().find((p) => p.id === id); return q && { feet: q.feet, mode: q.mode, tool: q.tool, worn: q.worn || null }; }, aid);
  const worn = async () => { const w = await F(() => window.__worn()); return { places: w.places, alpha: w.players.find((p) => p.id === aid) || null }; };
  // (the camera `back` m behind alpha (it faces -z, yaw 0), `side` m to its right (+x), `up` m over its
  // feet, looking at `at` m over its feet)
  const cam = async (back, side, up, at, lookSide = 0) => {
    const a = await alphaAt();
    const f = a.feet;
    await F((c) => window.__play.cam(c), [f[0] + side, f[1] + up, f[2] + back, f[0] + lookSide, f[1] + at, f[2]]);
  };
  const shot = async (name) => { await sleep(700); await film.screenshot({ path: path.join(out, `${name}.png`) }); console.log(`${name}.png`, JSON.stringify(await worn())); };
  await sleep(1500);
  console.log('alpha', aid, JSON.stringify(await alphaAt()));
  await A(() => window.__play.setView(0, 0));
  if (scene === 'back' || scene === 'holster' || scene === 'shotgun') {
    if (scene === 'shotgun') await A(() => window.__play.slot(3)); // (the gravity wand in hand, the shotgun worn)
    else await A(() => window.__play.swap()); // (1 again: the hands out, the gun put away)
    await sleep(1200);
    console.log('alpha now', JSON.stringify(await alphaAt()));
    if (scene === 'back' || scene === 'shotgun') {
      await cam(2.3, 0, 1.55, 1.15); await shot(`${scene}-behind`);
      await cam(1.7, -1.2, 1.35, 1.0); await shot(`${scene}-behind-left`);
      await cam(-2.3, 0.4, 1.5, 1.15); await shot(`${scene}-front`);
      await cam(-1.1, 0.1, 1.25, 1.05); await shot(`${scene}-front-close`);
      await cam(0.15, -1.9, 1.3, 1.0); await shot(`${scene}-side`);
      await cam(0.5, -1.1, 1.05, 0.9); await shot(`${scene}-left-hip`);
      await cam(0.5, 1.1, 1.05, 0.9); await shot(`${scene}-right-hip`);
    } else {
      await cam(0.25, 1.3, 1.05, 0.85); await shot('holster-right');
      await cam(1.6, 1.0, 1.4, 0.95); await shot('holster-behind-right');
      await cam(-1.6, 0.9, 1.4, 0.95); await shot('holster-front-right');
      await cam(1.7, -1.2, 1.35, 1.0); await shot('holster-behind-left');
    }
  } else if (scene === 'rack') {
    // (alpha faces the rack, -x; the camera before its right shoulder (-z), looking across at it, the
    // counter and the floor behind it)
    await A(() => window.__play.setView(Math.PI / 2, -0.45));
    await sleep(800);
    const camAt = async () => { const a = await alphaAt(); const f = a.feet; await F((c) => window.__play.cam(c), [f[0] - 0.55, f[1] + 1.45, f[2] - 1.75, f[0] + 0.15, f[1] + 0.8, f[2]]); };
    await camAt();
    let n = 0;
    const t0 = Date.now();
    fs.writeFileSync(path.join(out, 'times.txt'), '');
    const frame = async () => { await film.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) }); fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`); n++; };
    const filmFor = async (ms) => { const end = Date.now() + ms; while (Date.now() < end) await frame(); };
    await sleep(600);
    await film.screenshot({ path: path.join(out, 'rack-before.png') });
    console.log('rack-before.png', JSON.stringify(await worn()), JSON.stringify(await alphaAt()));
    await filmFor(1500);
    // look at the rifle on the rack (the gun object nearest its spot, 140.72, 0.92, 85.6) and E
    const looked = await A(() => window.__play.lookAt([140.72, 0.95, 85.6]));
    await filmFor(500);
    await A(() => window.__play.press('KeyE'));
    console.log('E at', JSON.stringify(looked));
    await filmFor(2600);
    await film.screenshot({ path: path.join(out, 'rack-swapped.png') });
    console.log('rack-swapped.png', JSON.stringify(await worn()), JSON.stringify(await alphaAt()));
    await A(() => window.__play.setView(Math.PI / 2 + 0.6, -0.1));
    await filmFor(1200);
    await A(() => window.__play.swap());
    await filmFor(2500);
    await film.screenshot({ path: path.join(out, 'rack-on-back.png') });
    console.log('rack-on-back.png', JSON.stringify(await worn()), JSON.stringify(await alphaAt()));
    console.log(JSON.stringify({ frames: n }));
  }
  // what the server says alpha wears, as alpha's own page got it in its snapshot
  console.log('alpha told', JSON.stringify(await A(() => { const q = window.__play.me(); return q && q.worn; })));
  console.log(JSON.stringify({ errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
