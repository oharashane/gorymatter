// D-169's pictures: the one wand and the vending machine by the hospital.
//   node train/runs/wand/film.js PORT OUTDIR
// The server runs with PLAY_START at the machine (`scenes.sh`), PLAY_HORDE=-, PLAY_SPIDERS=0. The page
// joins (no wand), and in the sun: the machine by the hospital from the forecourt; first person on 3
// with no wand (the reminder up); the glow on its button; E and the wand dropping into the tray; the
// glow on the wand in the tray; E and the gravity wand in hand on 3; the sword thrown at the wall
// beside the doors, lying there lost. Then the night: the machine from the forecourt and up close.
// FRAMES=1 films the walk up, the button, the drop and the pick up as OUTDIR/f*.png with times.txt
// (for mp4.sh). Prints what the server said happened at each step.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const FRAMES = process.env.FRAMES === '1';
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
  await sleep(1500);
  const P = (f, a) => page.evaluate(f, a);
  // the machine: the thing with WANDS on it
  const machine = await P(() => { const t = window.__play.things().find((x) => x.signs >= 2 && Math.hypot(x.at[0] - 4.19, x.at[2] - 162.9) < 1.5); return t ? t.at : null; });
  const me = await P(() => window.__play.me());
  console.log('machine at', JSON.stringify(machine), 'me at', JSON.stringify(me && me.feet), 'tool', me && me.tool);
  if (!machine) throw new Error('no machine drawn');
  // its frame: it faces -x (the hospital's doors face west)
  const face = [machine[0], machine[1], machine[2]];
  const at = (dx, y, dz) => [face[0] + dx, face[1] + y, face[2] + dz];
  const shot = async (name) => { await page.screenshot({ path: path.join(out, name) }); console.log('shot', name); };
  let n = 0, t0 = Date.now();
  const frame = async () => { if (!FRAMES) return; await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) }); fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`); n++; };
  const film = async (ms) => { const end = Date.now() + ms; do { await frame(); if (!FRAMES) await sleep(ms); } while (FRAMES && Date.now() < end); };
  if (FRAMES) { fs.writeFileSync(path.join(out, 'times.txt'), ''); t0 = Date.now(); }
  if (!FRAMES) {
    // the forecourt: the machine against the wall beside the doors, under the canopy
    await P((c) => window.__play.cam(c), [face[0] - 4.6, 1.9, face[2] + 2.6, face[0], 1.0, face[2] - 0.2]);
    await sleep(800);
    await shot('machine-sun.png');
    await P((c) => window.__play.cam(c), [face[0] - 2.3, 1.5, face[2] - 1.5, face[0], 1.05, face[2]]);
    await sleep(800);
    await shot('machine-close-sun.png');
    // the night
    await P(() => window.__play.sunPin(0));
    await P(() => window.__play.moon(0.0));
    await sleep(2500);
    await P((c) => window.__play.cam(c), [face[0] - 4.6, 1.9, face[2] + 2.6, face[0], 1.0, face[2] - 0.2]);
    await sleep(800);
    await shot('machine-night.png');
    await P((c) => window.__play.cam(c), [face[0] - 2.3, 1.5, face[2] - 1.5, face[0], 1.05, face[2]]);
    await sleep(800);
    await shot('machine-close-night.png');
    await P(() => window.__play.cam(null));
    await P(() => window.__play.sunPin(1));
    await sleep(2000);
    await P(() => window.__play.cam(null));
  }
  // first person: 3 picked, no wand
  await P(() => window.__play.slot(3));
  await P((a) => window.__play.lookAt(a), at(0, 1.3, 0));
  await sleep(700);
  const before = await P(() => { const m = window.__play.me(); return { tool: m.tool }; });
  // walk up to it from where we stand
  {
    await P((a) => window.__play.lookAt(a), at(0, 1.3, 0.1));
    await P(() => window.__play.keys.add('KeyW'));
    for (let i = 0; i < 80; i++) {
      await film(60);
      const f = await P(() => window.__play.me().feet);
      if (face[0] - f[0] < 2.3) break;
      await P((a) => window.__play.lookAt(a), at(0, 1.3, 0.1));
    }
    await P(() => window.__play.keys.delete('KeyW'));
    await film(400);
  }
  await P((a) => window.__play.lookAt(a), at(0, 1.25, 0));
  await sleep(500);
  if (!FRAMES) await shot('fp-no-wand-3.png');
  // the button: its glow
  const button = at(-0.03, 1.15, 0.33);
  await P((a) => window.__play.lookAt(a), button);
  await sleep(500);
  await film(600);
  if (!FRAMES) await shot('glow-button.png');
  // E: the wand drops into the tray
  const evs0 = await P(() => window.__play.ev());
  await P(() => window.__play.press('KeyE'));
  await film(250);
  if (!FRAMES) { await sleep(120); await shot('vend-drop.png'); }
  await film(900);
  // look into the tray: the glow on the wand there
  const tray = at(0.12, 0.27, 0);
  await P((a) => window.__play.lookAt(a), tray);
  await sleep(400);
  await film(700);
  if (!FRAMES) {
    await shot('glow-tray.png');
    await P((c) => window.__play.cam(c), [face[0] - 0.95, 0.85, face[2] - 1.15, face[0] + 0.1, 0.3, face[2]]);
    await sleep(500);
    await shot('tray-close.png');
    await P(() => window.__play.cam(null));
  }
  // E: in hand
  await P(() => window.__play.press('KeyE'));
  await sleep(300);
  await P((a) => window.__play.lookAt(a), at(-3, 1.4, 1.5));
  await film(1200);
  const after = await P(() => { const m = window.__play.me(); return { tool: m.tool }; });
  if (!FRAMES) await shot('fp-wand-3.png');
  // a second E at the button: a buzz, nothing more
  await P((a) => window.__play.lookAt(a), button);
  await sleep(400);
  await P(() => window.__play.press('KeyE'));
  await film(800);
  // the sword: 2, lit a moment
  await P(() => window.__play.slot(2));
  await P((a) => window.__play.lookAt(a), at(-4, 1.4, 2.5));
  await film(600);
  await P(() => window.__play.grab(true));
  await film(900);
  await P(() => window.__play.grab(false));
  await film(500);
  if (!FRAMES) {
    // thrown at the hospital's wall north of the doors: it stops there and lies, lost
    await P((a) => window.__play.lookAt(a), [face[0] + 0.85, 0.55, face[2] + 8.0]);
    await sleep(500);
    await P(() => window.__play.throw());
    await sleep(2500);
    const lost = await P(() => { const m = window.__play.me(); return { tool: m.tool }; });
    await P(() => window.__play.slot(3));
    await sleep(500);
    const on3 = await P(() => { const m = window.__play.me(); return { tool: m.tool }; });
    console.log('after the throw: tool on 2', lost.tool, 'on 3', on3.tool);
    await shot('lost-fp.png');
    const lw = await P(() => window.__play.looseWands());
    console.log('loose wands drawn', JSON.stringify(lw));
    const w = lw.length ? lw[lw.length - 1].at : [face[0] + 0.2, 0.2, face[2] + 7.3];
    await P((c) => window.__play.cam(c), [w[0] - 1.6, w[1] + 1.1, w[2] - 1.2, w[0], w[1], w[2]]);
    await sleep(600);
    await shot('lost-wand.png');
    await P(() => window.__play.cam(null));
  }
  const evs = await P(() => window.__play.ev());
  console.log(JSON.stringify({ before, after, events: evs - evs0, frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
