// D-162: the reminder of a vehicle's own keys, from the driver's seat, in the sun and at night.
//   node train/runs/keys/film.js PORT OUT_PREFIX
// The server runs with PLAY_SEAT=model (or `kits`, with PLAY_KIT_DEMO), PLAY_HORDE=-, PLAY_SPIDERS=0:
// the page joins, is put at the wheel, presses E to start the engine, and takes OUT_PREFIX-sun.png
// 2.5 s after it sat down (the reminder up); then the night pinned and the reminder brought up again
// (`__play.carKeys(true)`, as coming back from the pause does), OUT_PREFIX-night.png; then 16 s on,
// OUT_PREFIX-gone.png (faded). It prints what the reminder said and where it stood.
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const PITCH = Number(process.env.PITCH || 0);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  // (a name before the page loads: since names2 the page joins only with one)
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (e) {} });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
  for (let i = 0; i < 600 && (await page.evaluate(() => window.__play.mode())) !== 1; i++) await sleep(100);
  const sat = Date.now();
  const mode = await page.evaluate(() => window.__play.mode());
  await sleep(400);
  if (!process.env.NO_START) await page.evaluate(() => window.__play.press('KeyE'));
  await page.evaluate((p) => window.__play.look(p), PITCH);
  await sleep(Math.max(0, 2500 - (Date.now() - sat)));
  const sun = await page.evaluate(() => window.__play.carKeys());
  await page.screenshot({ path: `${out}-sun.png` });
  await page.evaluate(() => window.__play.sunPin(0));
  await sleep(2500);
  const night = await page.evaluate(() => window.__play.carKeys(true));
  await sleep(300);
  await page.screenshot({ path: `${out}-night.png` });
  await sleep(16000);
  const gone = await page.evaluate(() => window.__play.carKeys());
  await page.screenshot({ path: `${out}-gone.png` });
  const v = await page.evaluate(() => { const me = window.__play.me(); const v = window.__play.vehicles()[me.veh] || {}; return { model: v.model, name: v.name, keys: v.keys, kits: v.kits, riders: v.riders }; });
  console.log(JSON.stringify({ mode, v, sun, night: { shown: night.shown, box: night.box }, gone: { shown: gone.shown }, errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
