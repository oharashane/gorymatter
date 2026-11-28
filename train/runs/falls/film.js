// D-175's pictures: a player runs off a pillar (`PLAY_FALL_DEMO`), filmed from the side, the pillar
// and where they land in the picture.
//   node train/runs/falls/film.js PORT OUTDIR SERVERLOG
// The page joins as 'film', waits for the demo's line in the server's log, and films OUTDIR/f*.png
// with times.txt (for train/runs/carguns/mp4.sh). Prints the player's mode and place each half second.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, log] = process.argv;
const SECS = Number(process.env.SECS || 7);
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
  console.log('baked');
  const P = (f, a) => page.evaluate(f, a);
  let m = null;
  for (let i = 0; i < 1200 && !m; i++) {
    m = fs.readFileSync(log, 'utf8').match(/fall demo: player (\d+) on a pillar ([\d.]+) m tall at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) running along \(([-\d.]+), ([-\d.]+)\)/);
    if (!m) await sleep(100);
  }
  if (!m) throw new Error('no fall demo');
  const id = Number(m[1]);
  const h = Number(m[2]);
  const top = [Number(m[3]), Number(m[4]), Number(m[5])];
  const way = [Number(m[6]), 0, Number(m[7])];
  const left = [way[2], 0, -way[0]];
  // (between the pillar and where they come down, half its height up; from the side)
  const look = [top[0] + way[0] * 3, top[1] - h * 0.55, top[2] + way[2] * 3];
  const far = Number(process.env.FAR || h + 4);
  await P((cam) => window.__play.cam(cam), [look[0] + left[0] * far, look[1] + 1.5, look[2] + left[2] * far, look[0], look[1], look[2]]);
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const t0 = Date.now();
  let n = 0, said = -1;
  while (Date.now() - t0 < SECS * 1000) {
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    const t = (Date.now() - t0) / 1000;
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${t.toFixed(3)}\n`);
    n++;
    if (Math.floor(t * 2) !== said) {
      said = Math.floor(t * 2);
      const q = await P((id) => { const q = window.__play.players().find((p) => p.id === id); if (!q) return null; const o = q.eye != null ? window.__play.objAt(q.eye) : null; return { mode: q.mode, feet: q.feet, eye: o ? o.slice(0, 3) : null }; }, id);
      console.log(`${(said / 2).toFixed(1)} s:`, JSON.stringify(q));
    }
  }
  await P(() => window.__play.cam(null));
  console.log(JSON.stringify({ frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
