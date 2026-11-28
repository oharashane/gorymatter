// D-181's page measure: the page's frame time with the bats on the wing round the lamp in view
// (`PLAY_BATS_DEMO=lamps`), against a server without them (`PLAY_BATS=0`).
//   node train/runs/bats/cost.js PORT SERVERLOG
// Joins as 'cost', waits for the demo's line (or 20 s without one), sets the camera on the lamp
// (or where players start), lets it settle (`SETTLE`, 40 s), then reads the page's own frame times
// (`__frameMs`) and its render alone (`__play.frameCost`) over 10 s, and the bats it draws.
const fs = require('fs');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, log] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'cost'); } catch (e) {} });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; });
  let m = null;
  for (let i = 0; i < 200 && !m; i++) {
    m = fs.readFileSync(log, 'utf8').match(/bats demo: lamps, every flock to the lamp at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\), open toward \(([-\d.]+), ([-\d.]+)\)/);
    if (!m) await sleep(100);
  }
  // (the lamp and the way most open from it, from the demo's line, or `LAMP=x,y,z,dx,dz` for a server without bats)
  const v = m ? m.slice(1, 6).map(Number) : (process.env.LAMP || '0,6,250,1,0').split(',').map(Number);
  console.log('lamp', v.join(','));
  await page.evaluate((c) => window.__play.cam(c), [v[0] + v[3] * 10, 2.5, v[2] + v[4] * 10, v[0], v[1] - 0.5, v[2]]);
  // (`SETTLE` s for the flocks to come to the lamp: 40)
  await sleep(Number(process.env.SETTLE || 40) * 1000);
  await page.evaluate(() => { window.__frameMs.length = 0; });
  const seen = [];
  for (let i = 0; i < 10; i++) {
    await sleep(1000);
    seen.push(await page.evaluate(() => { const b = window.__play.bats(); return { drawn: b.length, flying: b.filter((x) => x.speed > 1.2 && !x.dead).length }; }));
  }
  const fm = await page.evaluate(() => window.__frameMs.slice());
  const render = await page.evaluate(() => window.__play.frameCost(30));
  fm.sort((a, b) => a - b);
  const mean = fm.reduce((a, b) => a + b, 0) / Math.max(1, fm.length);
  const flying = seen.reduce((a, s) => a + s.flying, 0) / seen.length;
  console.log(JSON.stringify({ frames: fm.length, meanMs: +mean.toFixed(2), p50: +(fm[fm.length >> 1] || 0).toFixed(2), p95: +(fm[Math.floor(fm.length * 0.95)] || 0).toFixed(2), renderMs: +render.toFixed(2), drawn: seen[seen.length - 1].drawn, flyingAvg: +flying.toFixed(1), errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
