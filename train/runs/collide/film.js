// D-170's picture: two players bumping, one pushing the other along, then one standing on the
// other's head, lifted by their jump, and sliding off as they walk away.
//   node train/runs/collide/film.js PORT OUTDIR
// The server runs with PLAY_BUMP_DEMO (two players of its own join and act it out, `collide.rs`),
// PLAY_HORDE=-, PLAY_SPIDERS=0 (`scenes.sh`). The page joins as 'film', waits for the two, and films
// them from the side, following their middle, as OUTDIR/f*.png with times.txt (for mp4.sh). Prints
// where the two were every second.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const SECS = Number(process.env.SECS || 13);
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
  // the two: everyone but me
  const two = async () => P(() => { const me = window.__play.you(); return window.__play.players().filter((q) => q.id !== me && q.feet).map((q) => ({ id: q.id, feet: q.feet })); });
  let them = [];
  for (let i = 0; i < 600 && them.length < 2; i++) { await sleep(100); them = await two(); }
  if (them.length < 2) throw new Error('the two never joined');
  console.log('the two at', JSON.stringify(them));
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const t0 = Date.now();
  let n = 0, said = -1;
  while (Date.now() - t0 < SECS * 1000) {
    them = await two();
    if (them.length >= 2) {
      const mid = [0, 1, 2].map((i) => (them[0].feet[i] + them[1].feet[i]) / 2);
      const top = Math.max(them[0].feet[1], them[1].feet[1]);
      // from the side (south of them, looking north), a little above, their middle in the frame
      await P((c) => window.__play.cam(c), [mid[0] + 0.5, mid[1] + 1.9 + (top - mid[1]) * 0.5, mid[2] + 5.5, mid[0], mid[1] + 1.2 + (top - mid[1]) * 0.6, mid[2]]);
    }
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    const t = (Date.now() - t0) / 1000;
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${t.toFixed(3)}\n`);
    n++;
    if (Math.floor(t) !== said) {
      said = Math.floor(t);
      console.log(`${said} s:`, them.map((q) => `${q.id} (${q.feet.map((v) => v.toFixed(2)).join(', ')})`).join('  '));
    }
  }
  await P(() => window.__play.cam(null));
  console.log(JSON.stringify({ frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
