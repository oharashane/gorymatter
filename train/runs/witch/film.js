// D-213's film: the witch in a dark yard at night (`scenes.sh`). One page joins as 'film' (the player,
// set down 12 m south of where she lays her tower) and looks away, so she is not seen, while a camera
// close over the tower watches her lay it stone by stone (until the server's log says it stands); then
// the player's own eye walks north into the tower and knocks it down and the scream comes (she is
// glimpsed by the tower). A camera inside the room by the yard shows her herd at its corners before
// the knock and leaving them after the scream; then one over where the player knocked it. Frames in OUTDIR/f*.png, stills by name.
//   node train/runs/witch/film.js PORT OUTDIR
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const BUILD = Number(process.env.BUILD || 150), HERD = Number(process.env.HERD || 9), AFTER = Number(process.env.AFTER || 20);
const TOWER = [114, 0.15, -21];
// (inside the room by one of its corners, under its ceiling, across to the far ones)
const roomCam = () => window.__play.cam([109.4, 2.2, -21.2, 104.8, 0.3, -27.6]);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); localStorage.setItem('gm-colour', '#ff4fd8'); } catch (e) {} });
  page.errs = [];
  page.on('pageerror', (e) => page.errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.15); window.__play.sunPin(0); });
  const P = (f, a) => page.evaluate(f, a);
  const frames = () => P(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  let n = 0;
  const t0 = Date.now();
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  const snap = async () => {
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${((Date.now() - t0) / 1000).toFixed(3)}\n`);
    n++;
  };
  const film = async (ms) => { const end = Date.now() + ms; while (Date.now() < end) { await frames(); await snap(); } };
  const still = async (name) => { await frames(); await page.screenshot({ path: path.join(out, `${name}.png`) }); console.log('still', name, ((Date.now() - t0) / 1000).toFixed(1)); };
  const ev0 = await P(() => Object.assign({}, window.__play.ev()));
  const evs = async () => { const e = await P(() => window.__play.ev()); const d = {}; for (const k of ['witch_laugh', 'witch_scream', 'witch_step', 'herd_cast', 'herd_order']) d[k] = (e[k] || 0) - (ev0[k] || 0); return d; };
  // (the player looks away south while she builds: she stays out of sight of anyone looking)
  await P(() => window.__play.setYaw(0));
  await P(() => window.__play.look(-0.1));
  const log = path.join(path.dirname(out), 'yard-server.log');
  const said = (w) => { try { return fs.readFileSync(log, 'utf8').includes(w); } catch (e) { return false; } };
  // A: close over the tower, from the south-west, until it stands (or BUILD s)
  await P((t) => window.__play.cam([t[0] - 1.7, t[1] + 1.4, t[2] - 1.9, t[0], t[1] + 0.25, t[2]]), TOWER);
  { const end = Date.now() + BUILD * 1000; while (Date.now() < end && !said('tower stands')) { await frames(); await snap(); } }
  await film(2500);
  await still('tower');
  // B1: high over the yard's corners, her herd standing in them, faces to the walls
  await P(roomCam);
  await film(6000);
  await still('corners');
  // C: the player's own eye, north into the tower
  await P(() => window.__play.cam(null));
  const me = await P(() => window.__play.me().feet);
  const toward = (p) => Math.atan2(-(p[0] - me[0]), -(p[2] - me[2]));
  await P((y) => window.__play.setYaw(y), toward(TOWER));
  await P(() => window.__play.look(-0.25));
  await P(() => window.__play.keys.add('KeyW'));
  let knocked = null;
  for (let i = 0; i < 300; i++) {
    await frames(); await snap();
    const f = await P(() => window.__play.me().feet);
    if (said('fell (') || Math.hypot(f[0] - TOWER[0], f[2] - TOWER[2]) < 0.4 || f[2] > TOWER[2] + 1.5) { knocked = (Date.now() - t0) / 1000; break; }
  }
  await film(600);
  await P(() => window.__play.keys.delete('KeyW'));
  const at = await P(() => window.__play.me().feet);
  await still('knocked');
  // the scream; then a look round for her
  let screamed = null;
  for (let i = 0; i < 120 && screamed === null; i++) { await frames(); await snap(); if ((await evs()).witch_scream > 0) screamed = (Date.now() - t0) / 1000; }
  // B2: the corners again as she sends the herd out of them (her touch may have killed the player)
  await P(roomCam);
  await film(HERD * 1000);
  await still('sent');
  // D: up over the yard, her coming
  await P((p) => window.__play.cam([p[0] + 7, p[1] + 7, p[2] - 7, p[0] - 1, p[1], p[2] + 1]), at);
  await film(AFTER * 1000);
  await still('after');
  console.log(JSON.stringify({ knocked, screamed, events: await evs(), frames: n, errs: page.errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
