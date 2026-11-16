// D-180: a layout from the street, in the sun (the avenue's views unless VIEWS is given).
//   node train/runs/city2/stills.js PORT OUTDIR
// A server of this build on PORT (`scenes.sh`); the page joins (gm-name `film`), pins the sun and
// takes stills: the boulevard's angled crossing with the west middle street, up the boulevard from
// its west mouth, the south-east street cutting its corner, and the town from high over the west.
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
    // the boulevard crossing the west middle street at (-41, 68), from the south-west, eye high
    crossing: [-62, 6, 50, -41, 1, 68],
    // up the boulevard from its west mouth at (-123, 41), toward the north-east corner
    boulevard: [-118, 5, 40, 0, 2, 82],
    // the south-east street from the east street, across the corner to the middle band
    corner: [118, 6, -92, 64, 1, -41],
    // high over the west, looking east over the town
    high: [-200, 110, 0, 0, 0, 0],
  };
  const layout = process.env.LAYOUT || 'avenue';
  for (const [name, c] of Object.entries(views)) {
    await p.evaluate((c) => window.__play.cam(c), c);
    await new Promise((r) => setTimeout(r, 1500));
    await p.screenshot({ path: `${out}/${layout}-${name}.png` });
  }
  console.log('stills', Object.keys(views).join(','), 'errors', JSON.stringify(errs));
  await b.close();
})();
