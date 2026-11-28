// D-189: stills of the compound. node train/runs/base/still.js PORT OUT.png "ex,ey,ez,tx,ty,tz" [...more OUT cam pairs]
// SUN=1 pins the sun up. Each still is taken once the page has baked the town.
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, ...rest] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); } catch (e) { /* none */ } document.cookie = `gm-name=${n}; path=/; max-age=86400; SameSite=Lax`; }, 'basecam');
  const errs = [];
  page.on('pageerror', (e) => { errs.push(e.message); console.log('page error:', e.message); });
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate((sun) => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(sun ? 1 : 0); }, process.env.SUN === '1');
  for (let i = 0; i + 1 < rest.length; i += 2) {
    const cam = rest[i + 1].split(',').map(Number);
    for (let k = 0; k < 20; k++) { await page.evaluate((c) => window.__play.cam(c), cam); await sleep(100); }
    await page.screenshot({ path: rest[i] });
    console.log('still', rest[i]);
  }
  console.log('page errors:', JSON.stringify(errs));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
