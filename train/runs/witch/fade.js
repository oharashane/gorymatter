// D-213's third addition's film: the witch at night in the dark yard (`fade.sh`), drawn 80% opaque
// shown and 7% faded (since its fourth addition; 85% and 15% in its third), her cloak one dark strip, no feet. One page joins as 'film' (the player, 12 m
// south of where she builds, looking away so she is not seen); a camera over the tower watches her
// fade in, float to it with her cloak dragging and build it stone by stone, until the server's log
// says it stands; then a camera beside and behind her follows her as she fades away to 7% and, of
// her own accord, back to 80%. The page's opacity of her (`__play.witch().op`) is written with each
// frame's time. Frames in OUTDIR/f*.png, stills by name, OUTDIR/ops.txt.
//   node train/runs/witch/fade.js PORT OUTDIR
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const BUILD = Number(process.env.BUILD || 150), AFTER = Number(process.env.AFTER || 40);
const TOWER = [114, 0.15, -21];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); localStorage.setItem('gm-colour', '#ff4fd8'); } catch (e) {} });
  page.errs = [];
  page.on('pageerror', (e) => page.errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  // (the player looks away south from the first: a slow page that looked her way before it was
  // turned had her hide and drop her stone)
  await page.waitForFunction(() => window.__play && window.__play.setYaw, null, { timeout: 600000 });
  await page.evaluate(() => { window.__play.setYaw(0); window.__play.look(-0.1); });
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.15); window.__play.sunPin(0); });
  const P = (f, a) => page.evaluate(f, a);
  const frames = () => P(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  let n = 0;
  const t0 = Date.now();
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  fs.writeFileSync(path.join(out, 'ops.txt'), '');
  const snap = async () => {
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    const w = await P(() => window.__play.witch());
    const t = ((Date.now() - t0) / 1000).toFixed(3);
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${t}\n`);
    fs.appendFileSync(path.join(out, 'ops.txt'), `${n} ${t} ${w.op.toFixed(3)} ${w.sheet ? 1 : 0} ${w.cloak}\n`);
    n++;
    return w;
  };
  const film = async (ms) => { const end = Date.now() + ms; while (Date.now() < end) { await frames(); await snap(); } };
  const still = async (name) => { await frames(); await page.screenshot({ path: path.join(out, `${name}.png`) }); const w = await P(() => window.__play.witch()); console.log('still', name, ((Date.now() - t0) / 1000).toFixed(1), JSON.stringify(w)); };
  // (stills close round her, not in the film: from the street side, from behind her, from the front;
  // her cloak and her hem seen at full size)
  const around = async (name) => {
    const w = await P(() => window.__play.witch());
    if (!w.at) return;
    const a = w.at;
    for (const [tag, dx, dz] of [['side', -2.4, 0], ['behind', -1.4, 2.0], ['front', -1.2, -2.0]]) {
      await P((c) => window.__play.cam(c), [a[0] + dx, a[1] + 0.2, a[2] + dz, a[0], a[1] - 0.5, a[2]]);
      await frames(); await frames();
      await page.screenshot({ path: path.join(out, `${name}-${tag}.png`) });
    }
    console.log('stills', name, ((Date.now() - t0) / 1000).toFixed(1), (await P(() => window.__play.witch())).op);
  };
  await P(() => window.__play.setYaw(0));
  await P(() => window.__play.look(-0.1));
  const log = path.join(path.dirname(out), 'fade-server.log');
  const said = (w) => { try { return fs.readFileSync(log, 'utf8').includes(w); } catch (e) { return false; } };
  const count = (w) => { try { return fs.readFileSync(log, 'utf8').split(w).length - 1; } catch (e) { return 0; } };
  // A: over the tower from the south-west, as she fades in and builds it, until it stands
  await P((t) => window.__play.cam([t[0] - 3.2, t[1] + 2.2, t[2] - 3.4, t[0] + 0.3, t[1] + 0.5, t[2] + 1.2]), TOWER);
  await film(4000);
  await still('comes');
  { const end = Date.now() + BUILD * 1000; let k = 0; while (Date.now() < end && !said('tower stands')) { await frames(); await snap(); if (said('laid stone 2 of') && k === 0) { k = 1; await still('building'); await around('built'); await P((t) => window.__play.cam([t[0] - 3.2, t[1] + 2.2, t[2] - 3.4, t[0] + 0.3, t[1] + 0.5, t[2] + 1.2]), TOWER); } } }
  // B: from the street beside her (west of her, clear of the walls), following, as she fades away
  // and back
  const follow = async () => {
    const w = await P(() => window.__play.witch());
    if (!w.at) return w;
    const a = w.at;
    await P((c) => window.__play.cam(c), [a[0] - 3.6, a[1] + 0.5, a[2] + 1.4, a[0], a[1] - 0.3, a[2]]);
    return w;
  };
  const awayAt = count('the witch fades away');
  let faded = null, back = null, end = Date.now() + AFTER * 1000, lowest = 1;
  while (Date.now() < end) {
    await follow(); await frames();
    const w = await snap();
    if (w.op >= 0) lowest = Math.min(lowest, w.op);
    if (faded === null && w.op >= 0 && w.op <= w.draw[0] + 0.002 && count('the witch fades away') > awayAt - 1) { faded = (Date.now() - t0) / 1000; await still('faded'); await around('ghost'); }
    if (faded !== null && back === null && w.op >= w.draw[1] - 0.002) { back = (Date.now() - t0) / 1000; await still('back'); end = Math.min(end, Date.now() + 3000); }
  }
  await still('end');
  console.log(JSON.stringify({ faded, back, lowest, frames: n, errs: page.errs }));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
