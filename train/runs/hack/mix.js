// D-212 with D-211, one command mode: a herd and a hacked robot selected together and sent with
// one click. node train/runs/hack/mix.js PORT OUTDIR, from scenes.sh with MIX=1 (SCENE=FILE as for
// film.js: `head` the robot's head object, `ways` its points). The page holds the hack on the robot
// until it is its; then, with the spawn spell, sets three city zombies down 5 m off to the side of
// the robot and casts the herd on them at once (before they are berserk), again on any not taken; then holds F,
// drags one box round the herd and the robot (both outlined), clicks the robot's first point and
// lets F go, and watches them go there. DUR seconds (45), VIEW="w,h" (1280,720), SUN=1. Frames
// OUTDIR/f*.png and times.txt, OUTDIR/log.json (what was selected, what was sent, where they went).
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const DUR = Number(process.env.DUR || 45), SUN = process.env.SUN === '1';
const VIEW = (process.env.VIEW || '1280,720').split(',').map(Number);
const HERD = 5;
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
  let sc = null;
  for (let i = 0; i < 600 && !sc; i++) { try { sc = JSON.parse(fs.readFileSync(process.env.SCENE, 'utf8')); } catch (e) { await new Promise((r) => setTimeout(r, 500)); } }
  if (!sc || sc.head == null) throw new Error('no scene');
  const HEAD = sc.head;
  const WAYS = (sc.ways || '').split(';').filter(Boolean).map((p) => p.split(',').map(Number));
  await page.waitForFunction((h) => !!window.__play.objAt(h), HEAD, { timeout: 120000 });
  await page.evaluate(() => { const P = window.__play; P.slot(6); P.spell(P.hack().spell); });
  const t0 = await page.evaluate(() => window.__play.serverT());
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  let n = 0, stage = 'hold', at = 0;
  const log = [];
  const P = (f, a) => page.evaluate(f, a);
  const lookAtObj = (id, dy) => P(([id, dy]) => {
    const Q = window.__play, o = Q.objAt(id); if (!o) return false;
    const c = Q.camPos(), dx = o[0] - c[0], dz = o[2] - c[2], h = o[1] + dy - c[1];
    Q.setYaw(Math.atan2(-dx, -dz)); Q.look(Math.atan2(h, Math.hypot(dx, dz))); return true;
  }, [id, dy]);
  let spots = [], herd = [], goal = null, robotAt = null;
  const shot = async (s) => {
    await page.screenshot({ path: path.join(out, `f${String(n).padStart(4, '0')}.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${n} ${s.toFixed(3)}\n`);
    n++;
  };
  const now = async () => (await P(() => window.__play.serverT())) - t0;
  for (;;) {
    const s = await now();
    if (s > DUR) break;
    const st = await P(() => window.__play.hack());
    if (stage === 'hold') {
      await lookAtObj(HEAD, 0);
      await P(() => window.__play.grab(true));
      if (st.state.units.length) {
        await P(() => window.__play.grab(false));
        robotAt = st.state.units[0].at;
        console.log(`at ${s.toFixed(2)} s: hacked ${st.state.units[0].key}`);
        log.push({ s, what: 'hacked', unit: st.state.units[0].key });
        stage = 'herd'; at = s;
      }
    } else if (stage === 'herd' && s > at + 0.8) {
      // three city zombies 5 m off, 55 degrees to the side of the robot (nearer the player than
      // the robot, so they come at the player, who is spared once they are held), then the herd
      const me = await P(() => window.__play.me().feet);
      const d = [robotAt[0] - me[0], robotAt[2] - me[2]], len = Math.hypot(d[0], d[1]) || 1;
      const f = [d[0] / len, d[1] / len], l = [f[1], -f[0]];
      const ca = Math.cos(55 * Math.PI / 180), sa = Math.sin(55 * Math.PI / 180);
      await P(() => window.__play.spellSet(1));
      await P(() => window.__play.spawnPick('city-zombie'));
      // (one side, else the other: a wall there and the spawn fizzles)
      for (const side of [1, -1]) {
        const w = [f[0] * ca + side * l[0] * sa, f[1] * ca + side * l[1] * sa], wl = [w[1], -w[0]];
        spots = [-1.3, 0, 1.3].map((k) => [me[0] + w[0] * 5 + wl[0] * k, me[1], me[2] + w[1] * 5 + wl[1] * k]);
        for (const p of spots) {
          await P((a) => window.__play.lookAt(a), p);
          await page.waitForTimeout(120);
          await P(() => window.__play.click());
          await page.waitForTimeout(400);
          await shot(await now());
        }
        const got = (await P((a) => window.__play.zombiesNear(a, 6), spots[1])).length;
        console.log(`side ${side}: ${got} zombies set down`);
        if (got) break;
      }
      await P((n) => window.__play.spellSet(n), HERD);
      const mid = spots[1];
      for (let i = 0; i < 8; i++) {
        const left = (await P((a) => window.__play.zombiesNear(a, 6), [mid[0], mid[1], mid[2]])).filter((z) => z.held === null);
        if (!left.length) break;
        await P((a) => window.__play.lookAt(a), left[0].at);
        await page.waitForTimeout(120);
        await P(() => window.__play.click());
        await page.waitForTimeout(500);
        await shot(await now());
      }
      herd = (await P(() => window.__play.herds())).mine;
      console.log(`at ${(await now()).toFixed(2)} s: the herd ${JSON.stringify(herd)}`);
      log.push({ s: await now(), what: 'herd', herd });
      stage = 'command'; at = await now();
    } else if (stage === 'command') {
      // F held: one box round the herd and the robot, then a click on the robot's first point
      const u = st.state.units[0];
      if (!u) { stage = 'watch'; continue; }
      // (up to four tries: the box must take the robot and the herd, and the click must not land on
      // one of them, which selects it instead; each try clicks a little nearer on the screen)
      let g = null, sel = null;
      goal = [WAYS[0][0], robotAt[1] - 1.0, WAYS[0][1]];
      for (let tr = 0; tr < 4; tr++) {
        const zs = [];
        for (const z of herd) { const a = await P((x) => window.__play.herdAt(x), z); if (a) zs.push(a); }
        const all = zs.concat([u.at]);
        const c = [0, 1, 2].map((k) => all.reduce((a, p) => a + p[k], 0) / all.length);
        await P((a) => window.__play.lookAt(a), [c[0], c[1] - 1.5, c[2]]);
        await page.waitForTimeout(250);
        await P(() => window.__play.herdCommand(true));
        await page.waitForTimeout(300);
        const vs = [];
        for (const p of all) vs.push(await P((a) => window.__play.hackProject(a), [p[0], p[1] + 0.3, p[2]]));
        const lo = [Math.min(...vs.map((v) => v[0])) - 0.2, Math.min(...vs.map((v) => v[1])) - 0.25];
        const hi = [Math.max(...vs.map((v) => v[0])) + 0.2, Math.max(...vs.map((v) => v[1])) + 0.25];
        await P(([x, y]) => window.__play.herdCursor(x, y), lo);
        await P(() => window.__play.herdDown());
        for (let k = 1; k <= 8; k++) {
          await P(([x, y]) => window.__play.herdCursor(x, y), [lo[0] + (hi[0] - lo[0]) * k / 8, lo[1] + (hi[1] - lo[1]) * k / 8]);
          await page.waitForTimeout(60);
          await shot(await now());
        }
        await P(() => window.__play.herdUp(false));
        sel = await P(() => window.__play.hack());
        console.log(`at ${(await now()).toFixed(2)} s: try ${tr}: selected robots ${JSON.stringify(sel.sel)}, zombies ${JSON.stringify(sel.herdSel)}`);
        log.push({ s: await now(), what: 'selected', robots: sel.sel, zombies: sel.herdSel });
        for (let k = 0; k < 8; k++) { await page.waitForTimeout(80); await shot(await now()); }
        if (!sel.sel.length || !sel.herdSel.length || (tr < 3 && sel.herdSel.length < herd.length)) continue;
        // (the point clicked: the robot's first point, or 2.5 m or 5 m either side of it across the
        // view, whichever is farthest on the screen from every unit, so no body stands over it)
        const me2 = await P(() => window.__play.camPos());
        const vd = [WAYS[0][0] - me2[0], WAYS[0][1] - me2[2]], vl = Math.hypot(vd[0], vd[1]) || 1, vp = [vd[1] / vl, -vd[0] / vl];
        let best = -1;
        for (const k of [0, 2.5, -2.5, 5, -5]) {
          const q = [WAYS[0][0] + vp[0] * k, robotAt[1] - 1.0, WAYS[0][1] + vp[1] * k];
          const v = await P((a) => window.__play.hackProject(a), q);
          if (v[2] >= 1 || Math.abs(v[0]) > 0.9 || Math.abs(v[1]) > 0.9) continue;
          const d = Math.min(...vs.map((w) => Math.hypot((w[0] - v[0]) * 16 / 9, w[1] - v[1])));
          if (d > best) { best = d; goal = q; g = [v[0], v[1] - 0.04 * tr]; }
        }
        for (let k = 1; k <= 6; k++) {
          await P(([x, y]) => window.__play.herdCursor(x, y), [hi[0] + (g[0] - hi[0]) * k / 6, hi[1] + (g[1] - hi[1]) * k / 6]);
          await page.waitForTimeout(60);
          await shot(await now());
        }
        await P(() => window.__play.herdDown());
        await P(() => window.__play.herdUp(false));
        const after = await P(() => window.__play.hack());
        if (JSON.stringify([after.sel, after.herdSel]) === JSON.stringify([sel.sel, sel.herdSel])) break;
        console.log(`at ${(await now()).toFixed(2)} s: try ${tr}: the click fell on a unit, again`);
        g = null;
      }
      if (!g) g = [NaN, NaN];
      console.log(`at ${(await now()).toFixed(2)} s: sent to ${goal[0].toFixed(1)},${goal[2].toFixed(1)} (screen ${g[0].toFixed(2)},${g[1].toFixed(2)})`);
      log.push({ s: await now(), what: 'sent', goal, screen: g });
      for (let k = 0; k < 8; k++) { await page.waitForTimeout(80); await shot(await now()); }
      await P(() => window.__play.herdCommand(false));
      stage = 'watch'; at = await now();
    } else if (stage === 'watch') {
      if (goal) await P((a) => window.__play.lookAt(a), [goal[0], goal[1], goal[2]]);
      if (n % 10 === 0) {
        const zs = [];
        for (const z of herd) { const a = await P((x) => window.__play.herdAt(x), z); if (a) zs.push(+Math.hypot(a[0] - goal[0], a[2] - goal[2]).toFixed(2)); }
        const u = st.state.units[0];
        log.push({ s, robot: u ? +Math.hypot(u.at[0] - goal[0], u.at[2] - goal[2]).toFixed(2) : null, zombies: zs, found: u && u.found, purge: u && u.purge });
      }
    }
    await shot(await now());
  }
  fs.writeFileSync(path.join(out, 'log.json'), JSON.stringify(log, null, 1));
  console.log('frames', n, 'page errors:', JSON.stringify(errs));
  console.log('last', JSON.stringify(log.filter((x) => x.robot !== undefined).slice(-3)));
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
