// D-180: the streets that are not always at right angles, from the street, in the sun.
//   node train/runs/city2/stills.js PORT OUTDIR
// A server of this build on PORT (`scenes.sh`); the page joins (gm-name `film`), pins the sun and
// takes stills from views of the bent outer streets: an angled crossing at the north main street's
// end, a bent stretch along the town's west side, and the town from high over its south-west.
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
(async () => {
  const b = await chromium.launch({ args: ['--use-angle=gl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const p = await b.newPage({ viewport: { width: 1280, height: 720 } });
  await p.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (e) {} });
  const errs = [];
  p.on('pageerror', (e) => errs.push(e.message));
  await p.goto(`http://127.0.0.1:${port}/`);
  await p.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await p.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); if (window.__play.sunPin) window.__play.sunPin(1); });
  await new Promise((r) => setTimeout(r, 2500));
  const views = (process.env.VIEWS && JSON.parse(process.env.VIEWS)) || {
    // the crossing at the east main street's north end, from the south, both its east-west arms bent
    crossing: [52, 9, 96, 41, 1, 124],
    // along the town's west side from its south-west corner, looking north up the bent stretches
    west: [-123, 7, -128, -118, 2, -60],
    // high over the south-west, looking north-east over the town
    high: [-175, 95, -175, -10, 0, -10],
  };
  for (const [name, c] of Object.entries(views)) {
    await p.evaluate((c) => window.__play.cam(c), c);
    await new Promise((r) => setTimeout(r, 1500));
    await p.screenshot({ path: `${out}/${name}.png` });
  }
  console.log('stills', Object.keys(views).join(','), 'errors', JSON.stringify(errs));
  await b.close();
})();
