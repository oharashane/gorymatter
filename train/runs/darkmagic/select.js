// D-203's addition's pictures, first person: dark magic's selection. Four sedans spawned in a row
// ahead; dark magic in selection mode; the aim on each of three in turn, clicked (the first plain,
// then shift: added), each outlined in magenta as it is selected; the aim on the fourth, outlined
// faint white (what a click would pick); stills of the outlines in the sun and at night; the box
// opened (Selection lit, "3 selected"), the words typed, Enter; the caster (recorded answers,
// selectscenes.sh) answers and the three get the cast.
//   node train/runs/darkmagic/select.js PORT OUTDIR
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const words = 'make these three heavier';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); localStorage.setItem('gm-dark-mode', 'selection'); } catch (e) {} });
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
  const note = async (what) => { const s = await P(() => window.__play.darkSel()); const d = await P(() => window.__play.dark()); console.log(`${((Date.now() - t0) / 1000).toFixed(2)} s ${what}: ${JSON.stringify(s)} said ${JSON.stringify(d.said)} casts ${JSON.stringify(d.casts.map((c) => [c.id, c.what, c.scope, c.targets, c.live]))}`); };
  const start = (await me()).feet;
  // four sedans in a row, 16 m ahead (the view faces -z), 6 m apart
  await key('Digit6');
  await P(() => window.__play.spawnPick('sedan'));
  // (tried along the row until four stand: a spot with something in it says "no room there")
  const spots = [];
  for (const dx of [-12, -6, 0, 6, 12, 18, 24]) {
    if (spots.length === 4) break;
    const s = [start[0] + dx, start[1], start[2] - 16];
    const before = await P(() => window.__play.vehicles().filter((v) => v).length);
    await P((a) => window.__play.lookAt(a), s);
    await sleep(300);
    await P(() => window.__play.click());
    await sleep(900);
    const after = await P(() => window.__play.vehicles().filter((v) => v).length);
    if (after > before) spots.push(s);
    else console.log('no sedan at', dx, (await P(() => window.__play.spells())).mine.why);
  }
  console.log('sedans at', JSON.stringify(spots.map((s) => s[0] - start[0])));
  await sleep(1500);
  // dark magic (6 again twice), selection mode
  await key('Digit6');
  await sleep(300);
  await key('Digit6');
  const look = (s) => P((a) => window.__play.lookAt([a[0], a[1] + 0.7, a[2]]), s);
  await look(spots[1]);
  await film(1200);
  await note('dark magic picked, the aim on the second');
  // the first three: plain, then shift, then shift
  for (const [i, op] of [[0, 'set'], [1, 'add'], [2, 'add']]) {
    await look(spots[i]);
    await film(400);
    await P((o) => window.__play.darkPick(0, 0, o), op);
    await film(700);
    await note(`clicked the ${i + 1}st/nd/rd (${op})`);
  }
  // the aim on the fourth: its faint outline
  await look(spots[3]);
  await film(1200);
  await note('the aim on the fourth');
  await shot('sun-selected.png');
  // the same at night
  await P(() => window.__play.sunPin(0));
  await film(2500);
  await shot('night-selected.png');
  // the box: Selection lit, the words, Enter
  await look(spots[1]);
  await P(() => window.__play.darkOpen());
  await film(600);
  for (let i = 1; i <= words.length; i += 4) { await P((t) => window.__play.darkType(t), words.slice(0, i)); await frame(); }
  await P((t) => window.__play.darkType(t), words);
  await film(500);
  await shot('box.png');
  await P(() => window.__play.darkEnter());
  await film(2500);
  await note('after');
  await shot('cast.png');
  // and universal: the box flipped by its button, no outlines
  await P(() => window.__play.darkMode('universal'));
  await film(1500);
  await note('universal');
  await shot('universal.png');
  const ev = await P(() => window.__play.ev());
  console.log(JSON.stringify({ events: { spell: ev.spell || 0, rule: ev.rule || 0, spell_fizzle: ev.spell_fizzle || 0 }, frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
