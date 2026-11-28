// D-145: the roadster driven by PLAY_ROADSTER_DEMO (launch, jump, jump0), filmed from the page.
//   node train/runs/loop2/film.js PORT OUTDIR
// After the lowrider's film.js (D-141). The server runs with PLAY_ROADSTER_DEMO=kind@at,again (and
// PLAY_HORDE=-, PLAY_SPIDERS=0); AT and AGAIN here are the same seconds. CAM is the camera (eye x, y,
// z, target x, y, z), or with FOLLOW=dx,dy,dz the eye that far from the car (in the world's axes),
// looking at it. SUN=1 pins the sun up. The page waits for the next round that starts after it is
// ready, then takes a frame as fast as it can from START (0.5) to END (12) s after the car was set
// down by the server's clock (OUTDIR/f*.png, and times.txt: each frame's second after it was set
// down), for ffmpeg to put together at their own times.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const AT = Number(process.env.AT), AGAIN = Number(process.env.AGAIN);
const CAM = (process.env.CAM || '').split(',').map(Number);
const FOLLOW = process.env.FOLLOW ? process.env.FOLLOW.split(',').map(Number) : null;
const SUN = process.env.SUN === '1';
const MODEL = process.env.MODEL || 'roadster';
const START = Number(process.env.START || 0.5), END = Number(process.env.END || 12);
(async () => {
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  const errs = [];
  page.on('pageerror', (e) => { errs.push(e.message); console.log('page error:', e.message); });
  // (a name to play, D-157's second addition)
  await page.addInitScript(() => localStorage.setItem('gm-name', 'film'));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(([c, sun]) => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(sun ? 1 : 0); if (c.length === 6) window.__play.cam(c); }, [CAM, SUN]);
  const serverS = () => page.evaluate(() => window.__play.serverT());
  const until = async (s) => { while ((await serverS()) < s) await sleep(40); };
  const follow = () => page.evaluate(([f, MODEL]) => {
    const v = window.__play.vehicles().find((v) => v.model === (MODEL));
    const p = v && window.__play.pose(v.chassis);
    if (!p) return null;
    window.__play.cam([p[0] + f[0], p[1] + f[1], p[2] + f[2], p[0], p[1] + 0.4, p[2]]);
    return p.slice(0, 3);
  }, [FOLLOW, MODEL]);
  const now = await serverS();
  const k = Math.max(0, Math.ceil((now + 2 - AT) / AGAIN));
  const t0 = AT + k * AGAIN;
  console.log('round', k, 'set down at', t0, 'now', now.toFixed(1));
  await until(t0 + START);
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  let n = 0;
  for (;;) {
    const s = (await serverS()) - t0;
    if (s > END) break;
    if (FOLLOW) await follow();
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${s.toFixed(3)}\n`);
    n++;
  }
  console.log('frames', n);
  console.log('page errors:', JSON.stringify(errs));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
