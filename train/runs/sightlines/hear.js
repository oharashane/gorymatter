// D-153's addition: SECS (10) from the driver's seat of a factory-built car with its sound, so the
// owner can hear its power unit (an electric track car's motor's whine).
//   node train/runs/sightlines/hear.js PORT OUT.mp4 MODEL [SECS]
// The server runs with PLAY_SEAT_DEMO=x,z,heading,600,MODEL:power (and PLAY_NO_LOWRIDER=1 at
// -9, -34.4, PLAY_HORDE=-, PLAY_SPIDERS=0). Once you sit in MODEL: the page's own sound is recorded
// (`__play.listen`) while the throttle is held from 1 s to HOLD s (SECS - 2), then the brake from
// BRAKE s (none unless given) to the end; the picture is Playwright's
// video of the page; ffmpeg cuts the video to the sound and puts the two together. The speed and
// the revs each half second go to OUT.json.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFileSync } = require('child_process');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, model, secsArg] = process.argv;
const SECS = Number(secsArg || 10), HOLD = Number(process.env.HOLD || SECS - 2), BRAKE = Number(process.env.BRAKE || 1e9);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
(async () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'hear-'));
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu', '--autoplay-policy=no-user-gesture-required'] });
  const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, recordVideo: { dir: tmp, size: { width: 1280, height: 720 } } });
  const page = await context.newPage();
  const born = Date.now();
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (_) { /* none */ } });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.sunPin(1); });
  await page.waitForFunction((m) => { const P = window.__play, me = P.me(); return me && me.mode === 1 && (P.vehicles()[me.veh] || {}).model === m; }, model, { timeout: 600000 });
  await page.evaluate(() => { window.__play.startAudio(); window.__play.lookIn(0, 0); });
  await sleep(3000);
  const engine = await page.evaluate(() => { const P = window.__play, me = P.me(); return { audio: P.audio(), engine: P.engine(me.veh), dash: P.vehicles()[me.veh].dash || null }; });
  const from = (Date.now() - born) / 1000;
  const heard = page.evaluate((s) => window.__play.listen(s), SECS);
  const log = [];
  const sample = async () => log.push(await page.evaluate(() => { const me = window.__play.me(); return { mph: +((me.kmh || 0) / 1.609).toFixed(1), rpm: Math.round(me.rpm || 0), gear: me.gear }; }));
  const t0 = Date.now();
  let held = false, braking = false;
  while (Date.now() - t0 < SECS * 1000) {
    const s = (Date.now() - t0) / 1000;
    if (!held && s >= 1) { await page.evaluate(() => window.__play.keys.add('KeyW')); held = true; }
    if (held && s >= HOLD) { await page.evaluate(() => window.__play.keys.delete('KeyW')); held = false; }
    if (!braking && s >= BRAKE) { await page.evaluate(() => window.__play.keys.add('KeyS')); braking = true; }
    await sample();
    await sleep(500);
  }
  await page.evaluate(() => window.__play.keys.delete('KeyS'));
  const url = await heard;
  fs.writeFileSync(path.join(tmp, 'sound.webm'), Buffer.from(url.split(',')[1], 'base64'));
  const video = page.video();
  await page.close();
  await context.close();
  const vpath = await video.path();
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-ss', from.toFixed(2), '-t', String(SECS), '-i', vpath, '-i', path.join(tmp, 'sound.webm'),
    '-map', '0:v', '-map', '1:a', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '23', '-c:a', 'aac', '-b:a', '160k', '-shortest', out]);
  fs.writeFileSync(out.replace(/\.mp4$/, '.json'), JSON.stringify({ model, ...engine, samples: log, errs }, null, 1));
  console.log(JSON.stringify({ out, from, engine, top: Math.max(...log.map((l) => l.mph)), maxRpm: Math.max(...log.map((l) => l.rpm)), errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
