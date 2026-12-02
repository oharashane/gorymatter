// D-212: the robot hack filmed from the hacker's own page. node train/runs/hack/film.js PORT OUTDIR
// SCENE=FILE: a JSON file (written by scenes.sh from the server's "hack demo" lines once the page
// has joined) with `head` the robot's head object to hack, `ways` "x,z;x,z;..." the points to queue
// (clicked, then shift-clicked, in command mode where each shows on the screen), and once the server
// sets it down `zombie` the zombie's pelvis object to send it at; DUR seconds (60), VIEW="w,h"
// (1280,720), SUN=1
// the sun pinned up. The page holds the hack spell on the robot (the left button held, the aim kept on
// its head) until it is its, then holds F (command mode), clicks the first point, shift-clicks the
// rest and the zombie, lets F go and watches the robot. Frames OUTDIR/f*.png and times.txt (each
// frame's server second from the first), and OUTDIR/log.json (what the page was told).
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const DUR = Number(process.env.DUR || 60), SUN = process.env.SUN === '1';
const VIEW = (process.env.VIEW || '1280,720').split(',').map(Number);
(async () => {
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: VIEW[0], height: VIEW[1] } });
  await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); } catch (e) { /* none kept */ } document.cookie = `gm-name=${n}; path=/; max-age=86400; SameSite=Lax`; }, process.env.NAME || 'hacker');
  const errs = [];
  page.on('pageerror', (e) => { errs.push(e.message); console.log('page error:', e.message); });
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate((sun) => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(sun ? 1 : 0); }, SUN);
  // (the scene, once the server has made it)
  let sc = null;
  for (let i = 0; i < 600 && !sc; i++) { try { sc = JSON.parse(fs.readFileSync(process.env.SCENE, 'utf8')); } catch (e) { await new Promise((r) => setTimeout(r, 500)); } }
  if (!sc || sc.head == null) throw new Error('no scene');
  const HEAD = sc.head;
  let ZOMBIE = sc.zombie;
  const WAYS = (sc.ways || '').split(';').filter(Boolean).map((p) => p.split(',').map(Number));
  await page.waitForFunction((h) => !!window.__play.objAt(h), HEAD, { timeout: 120000 });
  await page.evaluate(() => { const P = window.__play; P.slot(6); P.spell(P.hack().spell); });
  const t0 = await page.evaluate(() => window.__play.serverT());
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  let n = 0, stage = 'hold', at = 0, held = 0;
  const log = [];
  // (the view turned to look at an object: from the eye, its yaw and pitch)
  const lookAt = (id, dy) => page.evaluate(([id, dy]) => {
    const P = window.__play, o = P.objAt(id); if (!o) return false;
    const c = P.camPos(), dx = o[0] - c[0], dz = o[2] - c[2], h = o[1] + dy - c[1];
    P.setYaw(Math.atan2(-dx, -dz)); P.look(Math.atan2(h, Math.hypot(dx, dz))); return true;
  }, [id, dy]);
  for (;;) {
    const s = (await page.evaluate(() => window.__play.serverT())) - t0;
    if (s > DUR) break;
    const st = await page.evaluate(() => window.__play.hack());
    if (stage === 'hold') {
      await lookAt(HEAD, 0);
      await page.evaluate(() => window.__play.grab(true));
      if (st.state.units.length) {
        held = s;
        await page.evaluate(() => window.__play.grab(false));
        console.log(`at ${s.toFixed(2)} s: hacked ${st.state.units[0].key}`);
        log.push({ s, what: 'hacked', unit: st.state.units[0].key });
        stage = 'wait'; at = s;
      }
    } else if (stage === 'wait' && s > at + 1.0) {
      // command mode: the points, then the zombie
      await page.evaluate(() => window.__play.hackCommand(true));
      await page.waitForTimeout(300);
      const targets = WAYS.map((w) => [w[0], 0.1, w[1]]);
      for (let i = 0; i < targets.length; i++) {
        const v = await page.evaluate((p) => window.__play.hackProject(p), targets[i]);
        await page.evaluate(([x, y, sh]) => window.__play.hackClick(x, y, sh), [v[0], v[1], i > 0]);
        console.log(`at ${s.toFixed(2)} s: point ${i + 1} at screen ${v[0].toFixed(2)},${v[1].toFixed(2)}`);
        log.push({ s, what: 'point', i, screen: v });
        await page.waitForTimeout(400);
      }
      await page.waitForTimeout(700);
      await page.evaluate(() => window.__play.hackCommand(false));
      stage = 'watch';
    } else if (stage === 'watch' || stage === 'done') {
      const u = st.state.units[0];
      if (stage === 'watch') {
        // (the zombie, once the server has set it down and the page draws it: shift-clicked, queued)
        if (ZOMBIE == null) { try { ZOMBIE = JSON.parse(fs.readFileSync(process.env.SCENE, 'utf8')).zombie; } catch (e) { /* not yet */ } }
        const zo = ZOMBIE != null ? await page.evaluate((id) => window.__play.objAt(id), ZOMBIE) : null;
        if (zo) {
          await lookAt(ZOMBIE, 0.4);
          await page.evaluate(() => window.__play.hackCommand(true));
          await page.waitForTimeout(400);
          const v = await page.evaluate((o) => window.__play.hackProject([o[0], o[1] + 0.3, o[2]]), zo);
          await page.evaluate(([x, y]) => window.__play.hackClick(x, y, true), v);
          log.push({ s, what: 'zombie', screen: v });
          console.log(`at ${s.toFixed(2)} s: the zombie at screen ${v[0].toFixed(2)},${v[1].toFixed(2)}`);
          await page.waitForTimeout(700);
          await page.evaluate(() => window.__play.hackCommand(false));
          stage = 'done';
        } else if (u) await lookAt(u.eye, -0.6);
      } else if (u) await lookAt(u.eye, -0.6);
    }
    if (n % 15 === 0) log.push({ s, units: st.state.units.map((u) => ({ key: u.key, at: u.at, found: u.found, purge: u.purge, orders: u.orders })), cam: st.cam, say: st.state.say });
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${s.toFixed(3)}\n`);
    n++;
  }
  fs.writeFileSync(path.join(out, 'log.json'), JSON.stringify(log, null, 1));
  console.log('frames', n, 'hacked at', held, 'page errors:', JSON.stringify(errs));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
