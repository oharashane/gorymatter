// D-213's film (its second addition): the witch in a dark yard at night (`scenes.sh`). One page joins
// as 'film' (the player, set down 12 m south of where she builds her tower) and looks away, so she is
// not seen, while a camera over the tower watches her fade in, float to it with her cloak dragging,
// and build it stone by stone with her force (each stone forming on the ground beside it), until the
// server's log says it stands; she fades away. A camera inside the room by the yard shows her herd
// walking to its corners; then the player's own eye walks north into the tower and knocks it down,
// and the scream comes; then a camera over the player as she fades back near them, draws them toward
// her and sends her herd. Frames in OUTDIR/f*.png, stills by name.
//   node train/runs/witch/film.js PORT OUTDIR
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const BUILD = Number(process.env.BUILD || 150), CORNERS = Number(process.env.CORNERS || 18), AFTER = Number(process.env.AFTER || 25);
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
  const evs = async () => { const e = await P(() => window.__play.ev()); const d = {}; for (const k of ['witch_laugh', 'witch_scream', 'witch_step', 'witch_stone', 'witch_place', 'witch_fade', 'witch_pull', 'herd_cast', 'herd_order']) d[k] = (e[k] || 0) - (ev0[k] || 0); return d; };
  // (the player looks away south while she builds: she stays out of sight of anyone looking)
  await P(() => window.__play.setYaw(0));
  await P(() => window.__play.look(-0.1));
  const log = path.join(path.dirname(out), 'yard-server.log');
  const said = (w) => { try { return fs.readFileSync(log, 'utf8').includes(w); } catch (e) { return false; } };
  // A: over the tower from the south-west, until it stands (or BUILD s), and her fading away
  await P((t) => window.__play.cam([t[0] - 3.2, t[1] + 2.2, t[2] - 3.4, t[0] + 0.3, t[1] + 0.5, t[2] + 1.2]), TOWER);
  await film(3000);
  await still('comes');
  { const end = Date.now() + BUILD * 1000; let k = 0; while (Date.now() < end && !said('tower stands')) { await frames(); await snap(); if (said('laid stone 2 of') && k === 0) { k = 1; await still('building'); } } }
  await film(4500);
  await still('tower');
  // B1: inside the room by the yard, her herd walking to its corners, faces to the walls
  await P(roomCam);
  await film(CORNERS * 1000);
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
  // the scream; the player stands where they are, and a camera over them as she fades back near
  // them, draws them toward her and sends her herd
  await P((p) => window.__play.cam([p[0] + 6, p[1] + 6, p[2] - 6, p[0] - 1, p[1], p[2] + 1]), at);
  let screamed = null;
  for (let i = 0; i < 120 && screamed === null; i++) { await frames(); await snap(); if ((await evs()).witch_scream > 0) screamed = (Date.now() - t0) / 1000; }
  await film(AFTER * 1000);
  await still('after');
  const end = await P(() => window.__play.me().feet);
  console.log(JSON.stringify({ knocked, screamed, drawn: Math.hypot(end[0] - at[0], end[2] - at[2]), events: await evs(), frames: n, errs: page.errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
