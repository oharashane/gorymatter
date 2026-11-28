// D-203's pictures, first person: dark magic cast at a sedan. The page's player (PLAY_WAND=1) spawns a
// sedan ahead with the spawn spell, picks dark magic (6, 6 again twice), looks at the sedan, clicks
// (the box opens), types the words and presses Enter; the caster (recorded answers, scenes.sh) answers
// and the game applies the cast at its next tick: the spell's trail, the line every page shows, the
// spell list's line.
//   node train/runs/darkmagic/film.js PORT OUTDIR [WORDS]
// Frames OUTDIR/f*.png with times.txt (for train/runs/carguns/mp4.sh), stills OUTDIR/*.png; prints
// what the page saw (the list, the casts, the events) and its errors.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, wordsArg] = process.argv;
const words = wordsArg || 'make this car twice as heavy with stickier tyres';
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
  const me = () => P(() => { const m = window.__play.me(); return m && { feet: m.feet, tool: m.tool }; });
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
  const note = async (what) => { const d = await P(() => window.__play.dark()); console.log(`${((Date.now() - t0) / 1000).toFixed(2)} s ${what}: ${JSON.stringify({ open: d.open, model: d.model, said: d.said, casts: d.casts.map((c) => [c.id, c.what, c.changes, c.live]) })}`); };
  const start = (await me()).feet;
  // a sedan spawned 11 m ahead (the view faces -z)
  await key('Digit6');
  await P(() => window.__play.spawnPick('sedan'));
  const spot = [start[0], start[1], start[2] - 11];
  await P((a) => window.__play.lookAt(a), spot);
  await sleep(500);
  await P(() => window.__play.click());
  await sleep(3000);
  // dark magic: 6 again twice (spawn, despawn, dark magic)
  await key('Digit6');
  await sleep(300);
  await key('Digit6');
  await P((a) => window.__play.lookAt([a[0], a[1] + 0.8, a[2]]), spot);
  await film(1500);
  await note('dark magic picked');
  await shot('picked.png');
  await P(() => window.__play.darkOpen());
  await film(500);
  for (let i = 1; i <= words.length; i += 4) { await P((t) => window.__play.darkType(t), words.slice(0, i)); await frame(); }
  await P((t) => window.__play.darkType(t), words);
  await film(600);
  await shot('typed.png');
  await P(() => window.__play.darkEnter());
  await film(300);
  await note('sent');
  await film(2500);
  await note('after');
  await shot('cast.png');
  await film(3000);
  const ev = await P(() => window.__play.ev());
  console.log(JSON.stringify({ events: { spell: ev.spell || 0, rule: ev.rule || 0, spell_fizzle: ev.spell_fizzle || 0 }, frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
