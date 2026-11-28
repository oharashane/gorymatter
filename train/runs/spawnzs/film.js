// D-177's addition's pictures: a zombie or a spider spawned with the spell, berserk soon after,
// filmed in both views at once: the caster's own eye (OUTDIR/fp) and a camera standing off to the
// side of the caster and the spot (OUTDIR/side), a frame of each in turn.
//   node train/runs/spawnzs/film.js PORT OUTDIR SCENE
// SCENE is zombie (a city zombie) or spider; the server runs with PLAY_WAND=1, PLAY_HORDE=-,
// PLAY_SPIDERS=0, PLAY_START where the page's player stands (`scenes.sh`). The page joins as
// 'film', picks 6, the creature in the list, looks at the ground AHEAD m ahead and clicks; it films
// until the creature has the player (bitten, dead) or SECS s. Stills: OUTDIR/{fp,side}-*.png.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, scene] = process.argv;
const AHEAD = Number(process.env.AHEAD || (scene === 'spider' ? 13 : 11));
const SECS = Number(process.env.SECS || 16);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of ['fp', 'side']) fs.mkdirSync(path.join(out, d), { recursive: true });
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
  const frames = () => P(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  await sleep(2500);
  const start = (await me()).feet;
  const spot = [start[0], start[1], start[2] - AHEAD];
  // the side camera: off to the caster's right, between them and the spot, looking across
  const side = [start[0] + 9, start[1] + 3.2, start[2] - AHEAD * 0.45 + 2, start[0], start[1] + 0.8, start[2] - AHEAD * 0.5];
  const n = { fp: 0, side: 0 };
  const t0 = Date.now();
  for (const d of ['fp', 'side']) fs.writeFileSync(path.join(out, d, 'times.txt'), '');
  const snap = async (d) => {
    await page.screenshot({ path: path.join(out, d, `f${String(n[d]).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, d, 'times.txt'), `${n[d]} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    n[d]++;
  };
  // a frame of each view in turn
  const frame = async () => {
    await P((c) => window.__play.cam(c), side);
    await frames();
    await snap('side');
    await P(() => window.__play.cam(null));
    await frames();
    await snap('fp');
  };
  const film = async (ms) => { const end = Date.now() + ms; while (Date.now() < end) await frame(); };
  const shot = async (name) => {
    await P((c) => window.__play.cam(c), side);
    await frames();
    await page.screenshot({ path: path.join(out, `side-${name}.png`) });
    await P(() => window.__play.cam(null));
    await frames();
    await page.screenshot({ path: path.join(out, `fp-${name}.png`) });
    console.log('shot', name);
  };
  const note = async (what) => { const m = await me(); const s = await P(() => window.__play.spells()); console.log(`${((Date.now() - t0) / 1000).toFixed(2)} s ${what}: mode ${m && m.mode}, ${JSON.stringify(s)}`); };
  const evs0 = await P(() => Object.assign({}, window.__play.ev()));
  const evs = async () => { const e = await P(() => window.__play.ev()); const d = {}; for (const k of ['spell', 'spawned', 'vanished', 'spell_fizzle', 'grab', 'bite', 'turning', 'berserk']) d[k] = (e[k] || 0) - (evs0[k] || 0); return d; };
  // 6: the spell wand; the creature picked; looking at the ground ahead
  await key('Digit6');
  await P((f) => window.__play.spawnPick(f), scene === 'spider' ? 'spider' : 'city-zombie');
  await P((a) => window.__play.lookAt(a), spot);
  await film(1500);
  await note('picked');
  await P(() => window.__play.click());
  await film(600);
  await shot('puff');
  await note('cast');
  // (the eye at head height along the way it comes, so it stays in view as it comes on)
  await P((a) => window.__play.lookAt(a), [spot[0], start[1] + 1.4, spot[2]]);
  // it stands, then berserk; filmed until it has them or SECS
  let had = null;
  const end = Date.now() + SECS * 1000;
  let shotBerserk = false;
  while (Date.now() < end) {
    await frame();
    const t = (Date.now() - t0) / 1000;
    if (!shotBerserk && Date.now() > end - SECS * 1000 + 3500) { await shot('berserk'); shotBerserk = true; }
    const e = await evs();
    const m = await me();
    if (!had && (e.grab > 0 || e.bite > 0 || e.turning > 0 || (m && m.mode !== 0))) {
      had = t;
      await film(1200);
      await shot('caught');
      await film(1500);
      break;
    }
  }
  console.log(JSON.stringify({ scene, had, events: await evs(), frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
