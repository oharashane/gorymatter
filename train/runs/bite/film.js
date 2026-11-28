// D-185's pictures: a zombie's bite by contact (`PLAY_BITE_DEMO`): a standing one lunging head first
// at a player of the server's ("bitten"), or a crawler biting at their legs, filmed from the side,
// the day pinned so it is lit.
//   node train/runs/bite/film.js PORT OUTDIR SERVERLOG
// The page joins as 'film' (its gm-name), waits for the demo's line in the server's log, and films
// OUTDIR/f*.png with times.txt (for train/runs/carguns/mp4.sh).
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, log] = process.argv;
const SECS = Number(process.env.SECS || 14);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (e) {} document.cookie = 'gm-name=film; path=/; max-age=86400; SameSite=Lax'; });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
  console.log('baked');
  const P = (f, a) => page.evaluate(f, a);
  let m = null;
  for (let i = 0; i < 1200 && !m; i++) {
    m = fs.readFileSync(log, 'utf8').match(/bite demo \((\w+)\): player (\d+) at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\), the zombie at \(([-\d.]+), ([-\d.]+)\), along \(([-\d.]+), ([-\d.]+)\)/);
    if (!m) await sleep(100);
  }
  if (!m) throw new Error('no bite demo');
  const crawl = m[1] === 'crawl';
  const at = [Number(m[3]), Number(m[4]), Number(m[5])];
  const z = [Number(m[6]), at[1], Number(m[7])];
  const way = [Number(m[8]), 0, Number(m[9])];
  const left = [way[2], 0, -way[0]];
  const mid = [(at[0] + z[0]) / 2, at[1] + (crawl ? 0.4 : 1.0), (at[2] + z[2]) / 2];
  const far = Number(process.env.FAR || (crawl ? 3.2 : 4.0));
  await P((cam) => window.__play.cam(cam), [mid[0] + left[0] * far, mid[1] + (crawl ? 1.2 : 0.9), mid[2] + left[2] * far, mid[0], mid[1], mid[2]]);
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const t0 = Date.now();
  let n = 0;
  while (Date.now() - t0 < SECS * 1000) {
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    n++;
  }
  await P(() => window.__play.cam(null));
  console.log(JSON.stringify({ frames: n, errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
