// D-213's fourth addition's stills: the witch at 80% from her full side, three-quarter side, front
// and behind (cameras placed from her pelvis's facing, the side taken from the street, west of her),
// at night and in the pinned day, while she stands building her tower (`profile.sh`). Stills in
// OUTDIR/<light>-<angle>.png.
//   node train/runs/witch/profile.js PORT OUTDIR
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); localStorage.setItem('gm-colour', '#ff4fd8'); } catch (e) {} });
  page.errs = [];
  page.on('pageerror', (e) => page.errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  const P = (f, a) => page.evaluate(f, a);
  await P(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.15); window.__play.sunPin(0); window.__play.setYaw(0); window.__play.look(-0.1); });
  const frames = () => P(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  const log = path.join(path.dirname(out), 'profile-server.log');
  const said = (w) => { try { return fs.readFileSync(log, 'utf8').includes(w); } catch (e) { return false; } };
  // (shown, and her force on her first stone: she stands facing her tower)
  for (let i = 0; i < 600 && !said('laid stone 1 of'); i++) await frames();
  for (let i = 0; i < 300; i++) { const w = await P(() => window.__play.witch()); if (w.op >= 0.79) break; await frames(); }
  const shots = async (light) => {
    for (const [tag, deg, far] of [['side', 90, 2.6], ['three', 45, 2.8], ['front', 0, 2.8], ['behind', 180, 2.8]]) {
      const w = await P(() => window.__play.witch());
      const [x, y, z, ww] = [w.q[0], w.q[1], w.q[2], w.q[3]];
      // her facing (+z of her pelvis), level; her side the one west of her
      let f = [2 * (x * z + ww * y), 1 - 2 * (x * x + y * y)];
      const n = Math.hypot(f[0], f[1]) || 1; f = [f[0] / n, f[1] / n];
      let r = [f[1], -f[0]];
      if (r[0] > 0) r = [-r[0], -r[1]];
      const a = deg * Math.PI / 180, d = [f[0] * Math.cos(a) + r[0] * Math.sin(a), f[1] * Math.cos(a) + r[1] * Math.sin(a)];
      const p = w.at;
      await P((c) => window.__play.cam(c), [p[0] + d[0] * far, p[1] + 0.05, p[2] + d[1] * far, p[0], p[1] - 0.25, p[2]]);
      await frames(); await frames(); await frames();
      await page.screenshot({ path: path.join(out, `${light}-${tag}.png`) });
      console.log('still', light, tag, (await P(() => window.__play.witch())).op.toFixed(2));
    }
  };
  await shots('night');
  await P(() => window.__play.sunPin(1));
  for (let i = 0; i < 30; i++) await frames();
  await shots('lit');
  console.log(JSON.stringify({ errs: page.errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
