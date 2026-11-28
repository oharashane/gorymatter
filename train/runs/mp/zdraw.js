// zdraw: a page that joins a world with no zombies draws a zombie made after it joined. A server of
// this build (`target/release/play`, MP_BIN another) on PORT with no horde and no spiders, a zombie
// set down beside the start the first tick a player is on (`PLAY_ZOMBIE_AT`, which was the case
// drawn empty: its meshes were made in the tick the first change went out and taken as told, never
// sent); one headless page joins and waits for it; then every body on the page must be drawn with
// its mesh (`__play.meshless`: an object whose meshes have no vertices), the zombie's 14 parts
// among them, and the page must have thrown no errors. Prints PASS/FAIL lines and `zdraw: N passed, M
// failed`; exits 1 on a failure.
//   node train/runs/mp/zdraw.js [PORT]
'use strict';
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');

const ROOT = path.resolve(__dirname, '../../..');
const PORT = Number(process.argv[2] || 8451);
const BIN = process.env.MP_BIN || path.join(ROOT, 'target/release/play');
const OUT = process.env.MP_OUT || path.join(__dirname, 'out');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const results = [];
function check(name, pass, detail) {
  results.push(pass);
  console.log(`${pass ? 'PASS' : 'FAIL'} ${name}: ${detail}`);
}

(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const settings = path.join(OUT, 'zdraw-settings.json');
  fs.writeFileSync(settings, JSON.stringify({ settings: { horde: 0, horde_start: 0, spiders: 0, cabs: 0 } }));
  // (the start's square, a zombie 6 m off it at once, another 20 s of the server's on)
  const child = spawn('nice', ['-n', '19', 'taskset', '-c', '0-7', BIN, '--bind', `127.0.0.1:${PORT}`], {
    cwd: ROOT,
    env: Object.assign({}, process.env, { GORYMATTER_STATE: '', GORYMATTER_STATS: '', GORYMATTER_LAPS: '', GORYMATTER_SETTINGS: settings, PLAY_ZOMBIE_AT: '-33,-26' }),
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  let log = '';
  child.stdout.on('data', (d) => { log += d; });
  child.stderr.on('data', (d) => { log += d; });
  let browser = null;
  try {
    const t0 = Date.now();
    while (!log.includes('play: listening')) {
      if (Date.now() - t0 > 120000) throw new Error('the server did not listen in 120 s');
      await sleep(250);
    }
    browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
    const page = await browser.newPage();
    await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'zdraw'); } catch (e) { /* none kept */ } document.cookie = 'gm-name=zdraw; path=/; max-age=86400; SameSite=Lax'; });
    const errs = [];
    page.on('pageerror', (e) => errs.push(e.message));
    await page.goto(`http://127.0.0.1:${PORT}/`);
    await page.waitForFunction(() => window.__play && window.__play.snaps && window.__play.snaps() > 10, null, { timeout: 200000 });
    // (the zombie's parts: the objects whose meshes are a body's parts, not a player's)
    const look = () => page.evaluate(() => {
      const P = window.__play;
      // (a zombie's part: a drawn mesh named as a body's part, of no player, no robot, no human)
      const ids = [];
      for (let id = 0; id < 100000 && ids.length < 400; id++) {
        const info = P.objInfo(id);
        if (info === null) { if (id > 20000) break; continue; }
        let c = [];
        try { c = JSON.parse(info); } catch (e) { /* none */ }
        if (c.some((q) => q && q.part && q.who === undefined && q.robot === undefined && !q.human)) ids.push(id);
      }
      return { parts: ids.length, bare: P.meshless(ids), all: P.meshless(null) };
    });
    const waitParts = async (n, ms) => { const e = Date.now() + ms; let s = await look(); while (s.parts < n && Date.now() < e) { await sleep(300); s = await look(); } return s; };
    const first = await waitParts(14, 20000);
    check('a zombie made the tick the page came is drawn with its body', first.parts >= 14 && first.bare === 0 && first.all === 0, `${first.parts} zombie parts on the page, ${first.bare} of them drawn empty; of every body on the page ${first.all} drawn empty`);
    await page.evaluate(() => { document.getElementById('lock').hidden = true; });
    check('no page errors', !errs.length, errs.length ? errs.slice(0, 3).join(' | ') : 'none');
    await browser.close(); browser = null;
  } catch (e) {
    check('run', false, e.stack || String(e));
  } finally {
    if (browser) await browser.close();
    child.kill('SIGTERM');
  }
  const failed = results.filter((r) => !r).length;
  console.log(`zdraw: ${results.length - failed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})();
