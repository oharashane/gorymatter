// D-167: electric cars have only drive and reverse; a charging post in the pit stop.
//   node train/runs/ev/film.js PORT OUT_PREFIX SCENE
// SCENE is one of:
//   dash     the server runs with PLAY_SEAT=model (an electric): the page is put at its wheel,
//            starts it with E and takes OUT_PREFIX-D.png (its dash in drive); presses C (the
//            paddle down), OUT_PREFIX-R.png (reverse, the rear camera up); then mashes the paddles
//            2 s and prints every gear its dash's window showed.
//   charger  the server runs with PLAY_PIT_CHARGE_DEMO=model+model,share,secs: the page waits for
//            each of the pit stop's two posts to have a car on its cable and takes
//            OUT_PREFIX-east-sun.png and -west-sun.png (each post with its car, from the lane),
//            -lane-sun.png (down the pit lane from its east end: both bays against the pit wall,
//            the lane open), -back-sun.png (the same from its west end), and east and lane at night.
// The name is set before the page loads (the page joins only with one).
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, scene] = process.argv;
const PITCH = Number(process.env.PITCH || -0.22);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'evfilm'); } catch (e) { /* none kept */ } document.cookie = 'gm-name=evfilm; path=/; max-age=86400; SameSite=Lax'; });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
  if (scene === 'dash') {
    for (let i = 0; i < 900 && (await page.evaluate(() => window.__play.mode())) !== 1; i++) await sleep(100);
    const mine = () => page.evaluate(() => { const me = window.__play.me(); const d = window.__play.dash().find((c) => c.veh === me.veh) || {}; const v = window.__play.vehicles()[me.veh] || {}; return { model: v.model, gear: d.gear, ev: d.ev, cell: d.cell, sent: me.gear, keys: v.keys }; });
    await sleep(600);
    await page.evaluate(() => window.__play.press('KeyE'));
    await page.evaluate((p) => window.__play.look(p), PITCH);
    await sleep(2500);
    const d = await mine();
    await page.screenshot({ path: `${out}-D.png` });
    await page.keyboard.press('KeyC');
    await sleep(1500);
    const r = await mine();
    await page.screenshot({ path: `${out}-R.png` });
    // the paddles mashed: every glyph the window shows and every gear the server sends
    const shown = new Set(), sent = new Set();
    for (let i = 0; i < 24; i++) {
      await page.keyboard.press(i % 3 === 2 ? 'KeyR' : 'KeyC');
      await sleep(90);
      const m = await mine();
      shown.add(m.gear); sent.add(m.sent);
    }
    await page.keyboard.press('KeyR');
    await sleep(400);
    const back = await mine();
    console.log(JSON.stringify({ scene, drive: d, reverse: r, mashed: { shown: [...shown], sent: [...sent] }, after: back, errs }));
  } else {
    // (the pit stop's posts are the last two; wait for a car on each one's cable)
    const n = (await page.evaluate(() => window.__play.battery().posts)).length;
    const PITS = [n - 2, n - 1];
    for (let i = 0; i < 1200; i++) {
      const b = await page.evaluate(() => window.__play.battery());
      if (PITS.every((k) => b.posts[k] && b.posts[k].cable)) break;
      await sleep(250);
    }
    const posts = await page.evaluate(() => window.__play.battery().posts);
    const [e, w] = PITS.map((k) => posts[k].at);
    const cams = {
      // each post with its car, from the lane's side
      east: [e[0] + 7.5, 2.1, e[2] - 9.5, e[0] - 0.5, 1.0, e[2] - 1.2],
      west: [w[0] + 7.5, 2.1, w[2] - 9.5, w[0] - 0.5, 1.0, w[2] - 1.2],
      // down the lane from over its east end: both bays against the pit wall (the near one and,
      // past the 18-wheeler's pad, the far one), the lane open beside them
      lane: [e[0] + 22, 8.0, e[2] - 6.5, w[0] + 8, 0, w[2] - 2.5],
      // and back up it from over its west end
      back: [w[0] - 22, 8.0, w[2] - 6.5, e[0] - 8, 0, e[2] - 2.5],
    };
    const shot = async (name, tag) => { await page.evaluate((c) => window.__play.cam(c), cams[name]); await sleep(1200); await page.screenshot({ path: `${out}-${name}-${tag}.png` }); };
    await shot('east', 'sun');
    const filling = await page.evaluate(() => window.__play.battery().posts);
    await shot('west', 'sun');
    await shot('lane', 'sun');
    await shot('back', 'sun');
    await page.evaluate(() => window.__play.sunPin(0));
    await sleep(2500);
    await shot('east', 'night');
    await shot('lane', 'night');
    console.log(JSON.stringify({ scene, posts: filling, cams, errs }));
  }
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
