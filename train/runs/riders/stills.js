// D-192: the real player in every seat, as another player sees them in third person.
//   node train/runs/riders/stills.js PORT OUT_DIR
// The server runs with PLAY_SEAT_DEMO=x,z,heading,secs,models (the first page to join is put in each
// model in turn, its engine running), PLAY_NO_LOWRIDER=1, PLAY_HORDE=-, PLAY_SPIDERS=0. Two pages
// join: "Rider" first (seated by the hook), then "Watcher". For each model, once the rider sits in it,
// the rider looks ahead, then left and down; the watcher's camera stands off the rider's side and
// front and takes `<model>-ahead.png` and `<model>-look.png`. It prints where it saw the rider's parts.
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const MODELS = (process.env.MODELS || 'motorbike+ebike+jeep+tuktuk+heli').split('+');
const SECS = Number(process.env.SECS || 12);
const fs = require('fs');
const path = require('path');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function open(browser, name) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); } catch (e) {} }, name);
  page.errs = [];
  page.on('pageerror', (e) => page.errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
  return page;
}
let rider = null, watcher = null, id = null;
// the watcher's still of the rider now, the camera off the vehicle's left and a little ahead
async function shoot(model, label) {
  const at = await watcher.evaluate((who) => {
    const P = window.__play, me = P.players().find((q) => q.id === who), v = me && P.vehicles()[me.veh], c = v && P.drawnPose(v.chassis);
    const parts = {};
    for (const n of ['pelvis', 'head', 'forearm_l', 'forearm_r', 'foot_l', 'foot_r']) parts[n] = P.part(who, n);
    return { c, parts, kmh: me ? me.kmh : null };
  }, id);
  if (!at.c || !at.parts.pelvis) return { model, label, missing: true };
  const [x, y, z, w] = at.c.slice(3);
  const rot = (l) => { const ix = w * l[0] + y * l[2] - z * l[1], iy = w * l[1] + z * l[0] - x * l[2], iz = w * l[2] + x * l[1] - y * l[0], iw = -x * l[0] - y * l[1] - z * l[2]; return [ix * w + iw * -x + iy * -z - iz * -y, iy * w + iw * -y + iz * -x - ix * -z, iz * w + iw * -z + ix * -y - iy * -x]; };
  // (under way, a little ahead of where the page last drew it: the still is taken a moment later)
  const lead = rot([0, 0, ((at.kmh || 0) / 3.6) * 0.3]);
  const p = at.parts.pelvis.map((u, i) => u + lead[i]), far = model === 'heli' ? 3.2 : 2.6, off = rot([far, 0.7, 1.6]);
  await watcher.evaluate((c) => window.__play.cam(c), [p[0] + off[0], p[1] + off[1], p[2] + off[2], p[0], p[1] + 0.25, p[2]]);
  await sleep(150);
  const file = path.join(out, `${model}-${label}.png`);
  await watcher.screenshot({ path: file });
  await watcher.evaluate(() => window.__play.cam(null));
  return { model, label, file, kmh: at.kmh, parts: Object.fromEntries(Object.entries(at.parts).map(([k, v]) => [k, v && v.map((u) => +u.toFixed(2))])) };
}
(async () => {
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  rider = await open(browser, 'Rider');
  id = await rider.evaluate(() => window.__play.you());
  // (the mouse looks, not steers: M, so the look below is the rider's own, not the wheel's)
  await rider.keyboard.press('KeyM');
  const steers = await rider.evaluate(() => window.__play.mouseSteer());
  watcher = await open(browser, 'Watcher');
  const seen = [];
  const done = new Set();
  const t0 = Date.now();
  while (done.size < MODELS.length && Date.now() - t0 < (MODELS.length + 2) * SECS * 1000 * 3) {
    const now = await rider.evaluate(() => { const P = window.__play, me = P.me(); return me && me.mode === 1 ? (P.vehicles()[me.veh] || {}).model : null; });
    if (!now || done.has(now) || !MODELS.includes(now)) { await sleep(300); continue; }
    done.add(now);
    await sleep(3000);
    for (const [label, look] of [['ahead', [0, 0]], ['look', [0.9, -0.3]]]) {
      await rider.evaluate((l) => window.__play.lookIn(l[0], l[1]), look);
      await sleep(1200);
      const at = await watcher.evaluate((who) => {
        const P = window.__play, me = P.players().find((q) => q.id === who), v = me && P.vehicles()[me.veh], c = v && P.drawnPose(v.chassis);
        const parts = {};
        for (const n of ['pelvis', 'head', 'forearm_l', 'forearm_r', 'foot_l']) parts[n] = P.part(who, n);
        return { c, parts };
      }, id);
      if (!at.c || !at.parts.pelvis) { seen.push({ model: now, label, missing: true }); continue; }
      // (the camera off the rider's side and a little ahead, in the vehicle's frame turned to the world)
      const [x, y, z, w] = at.c.slice(3);
      const rot = (l) => { const ix = w * l[0] + y * l[2] - z * l[1], iy = w * l[1] + z * l[0] - x * l[2], iz = w * l[2] + x * l[1] - y * l[0], iw = -x * l[0] - y * l[1] - z * l[2]; return [ix * w + iw * -x + iy * -z - iz * -y, iy * w + iw * -y + iz * -x - ix * -z, iz * w + iw * -z + ix * -y - iy * -x]; };
      const p = at.parts.pelvis, far = now === 'heli' ? 3.2 : 2.6, off = rot([far, 0.7, 1.6]);
      await watcher.evaluate((c) => window.__play.cam(c), [p[0] + off[0], p[1] + off[1], p[2] + off[2], p[0], p[1] + 0.25, p[2]]);
      await sleep(500);
      const file = path.join(out, `${now}-${label}.png`);
      await watcher.screenshot({ path: file });
      await watcher.evaluate(() => window.__play.cam(null));
      seen.push({ model: now, label, file, parts: Object.fromEntries(Object.entries(at.parts).map(([k, v]) => [k, v && v.map((u) => +u.toFixed(2))])) });
    }
    await rider.evaluate(() => window.__play.lookIn(0, 0));
    // (a bike under way, the feet up on its pegs or pedalling, then stopped again, the feet down:
    // the owner, 2026-11-18, "should come up (legs bent) when riding/moving")
    if (now === 'motorbike' || now === 'ebike') {
      const keys = (add, del) => rider.evaluate(([a, d]) => { const k = window.__play.keys; for (const x of d) k.delete(x); for (const x of a) k.add(x); }, [add, del]);
      await keys(['KeyW'], []);
      await sleep(now === 'motorbike' ? 1800 : 3000);
      seen.push(await shoot(now, 'moving'));
      await keys(['KeyS'], ['KeyW']);
      await sleep(2500);
      await keys([], ['KeyS']);
      await sleep(1500);
      seen.push(await shoot(now, 'stopped'));
    }
  }
  console.log(JSON.stringify({ steers, seen, errs: [...rider.errs, ...watcher.errs] }, null, 1));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
