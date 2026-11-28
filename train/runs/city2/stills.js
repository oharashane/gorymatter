// D-180: a layout from the street, in the sun (LAYOUT's views, the avenue's unless given, or VIEWS).
//   node train/runs/city2/stills.js PORT OUTDIR
// A server of this build on PORT (`scenes.sh`); the page joins (gm-name `film`), pins the sun and
// takes stills: of the avenue, the boulevard's angled crossing with the west middle street, up the
// boulevard from its west mouth, the south-east street cutting its corner, and the town from high
// over the west; of the crescent, its plaza, the court house and the corner building moved round
// it, its curved street, and the town from high;
// of the old town, its ring, a street out across it, a wedge between two, and the town from high.
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
(async () => {
  const b = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const p = await b.newPage({ viewport: { width: 1280, height: 720 } });
  await p.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (e) {} });
  const errs = [];
  p.on('pageerror', (e) => errs.push(e.message));
  await p.goto(`http://127.0.0.1:${port}/`);
  await p.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await p.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); if (window.__play.sunPin) window.__play.sunPin(1); });
  await new Promise((r) => setTimeout(r, 2500));
  const layout = process.env.LAYOUT || 'avenue';
  const views = (process.env.VIEWS && JSON.parse(process.env.VIEWS)) || {
    avenue: {
      // the boulevard crossing the west middle street at (-41, 68), from the south-west, eye high
      crossing: [-62, 6, 50, -41, 1, 68],
      // up the boulevard from its west mouth at (-123, 41), toward the north-east corner
      boulevard: [-118, 5, 40, 0, 2, 82],
      // the south-east street from the east street, across the corner to the middle band
      corner: [118, 6, -92, 64, 1, -41],
      // high over the west, looking east over the town
      high: [-200, 110, 0, 0, 0, 0],
    },
    crescent: {
      // the plaza where the middle block stood, from its south-west
      plaza: [-34, 6, -30, 0, 2, 0],
      // north from the plaza to the court house, moved onto the block between the north streets
      court: [0, 5, 22, 0, 4, 82],
      // east from the plaza to the middle block, moved across its east street: the corner building
      corner: [14, 5, 4, 82, 4, 0],
      // the crescent from its west end, along its curve
      crescent: [-119, 5, 34, -86, 1, -20],
      // high over the south-west, looking north-east over the town
      high: [-190, 110, -190, 0, 0, 0],
    },
    'old-town': {
      // along the ring from the north, round toward the east
      ring: [-30, 6, 86, 50, 1, 62],
      // out along a street from the middle block's north-east corner, crossing the ring
      radial: [44, 5, 46, 100, 1, 123],
      // a wedge between two streets out, from the ring in the south-east
      wedge: [60, 6, -40, 110, 1, -110],
      // high over the south-east, looking north-west over the town
      high: [190, 110, -190, 0, 0, 0],
    },
    diagonal: {
      // high over the south-west, looking north-east across the diagonal streets
      high: [-190, 110, -190, 0, 0, 0],
      // from the south edge street up a diagonal, eye high
      street: [-60, 5, -118, 0, 2, -60],
      // over a diamond block's turned buildings from a crossing
      block: [40, 14, -60, 80, 4, -100],
      // the boulevard, low
      boulevard: [-100, 6, -100, -60, 2, -60],
    },
    quarter: {
      // high over the south-east, looking north-west over the patchwork
      high: [190, 110, -190, 0, 0, 0],
      // the court house and the middle block side by side along the north edge, from the south
      places: [0, 8, 0, 0, 4, 82],
      // a crooked street of houses, eye high, from the south edge street
      street: [-60, 4, -118, -40, 2, -60],
      // over the rooftops from the east
      roofs: [118, 18, -40, 40, 2, -60],
    },
  }[layout];
  for (const [name, c] of Object.entries(views)) {
    await p.evaluate((c) => window.__play.cam(c), c);
    await new Promise((r) => setTimeout(r, 1500));
    await p.screenshot({ path: `${out}/${layout}-${name}.png` });
  }
  console.log('stills', Object.keys(views).join(','), 'errors', JSON.stringify(errs));
  await b.close();
})();
