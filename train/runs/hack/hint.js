// D-212's 2nd addition: command mode's words clear of the spells list. node train/runs/hack/hint.js
// PORT OUTDIR, from hint.sh (SCENE=FILE as for film.js: `head` the robot's head object). The page
// holds the hack on the robot until it is its (so the words are their longest, a robot's orders
// with them), then for each window size (VIEWS="w,h;w,h", 1280,720 and 1024,640) shows the spells
// list (the spell picked again), holds F, and measures the words' box and the list's: they must not
// meet. A still each, OUTDIR/hint-WxH.png; the boxes in OUTDIR/hint.json. Exit 1 on a meeting.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out] = process.argv;
const VIEWS = (process.env.VIEWS || '1280,720;1024,640').split(';').map((v) => v.split(',').map(Number));
(async () => {
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: VIEWS[0][0], height: VIEWS[0][1] } });
  await page.addInitScript((n) => { try { localStorage.setItem('gm-name', n); } catch (e) { /* none kept */ } document.cookie = `gm-name=${n}; path=/; max-age=86400; SameSite=Lax`; }, 'hinter');
  const errs = [];
  page.on('pageerror', (e) => { errs.push(e.message); console.log('page error:', e.message); });
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.moon(0.3); window.__play.sunPin(1); });
  let sc = null;
  for (let i = 0; i < 600 && !(sc && sc.head != null); i++) { try { sc = JSON.parse(fs.readFileSync(process.env.SCENE, 'utf8')); } catch (e) { /* not yet */ } if (!(sc && sc.head != null)) await new Promise((r) => setTimeout(r, 500)); }
  if (!sc || sc.head == null) throw new Error('no scene');
  const HEAD = sc.head;
  await page.waitForFunction((h) => !!window.__play.objAt(h), HEAD, { timeout: 120000 });
  await page.evaluate(() => { const P = window.__play; P.slot(6); P.spell(P.hack().spell); });
  const P = (f, a) => page.evaluate(f, a);
  for (let i = 0; i < 400; i++) {
    await P((id) => { const Q = window.__play, o = Q.objAt(id); if (!o) return; const c = Q.camPos(), dx = o[0] - c[0], dz = o[2] - c[2]; Q.setYaw(Math.atan2(-dx, -dz)); Q.look(Math.atan2(o[1] - c[1], Math.hypot(dx, dz))); }, HEAD);
    await P(() => window.__play.grab(true));
    if ((await P(() => window.__play.hack())).state.units.length) break;
    await page.waitForTimeout(50);
  }
  await P(() => window.__play.grab(false));
  const units = (await P(() => window.__play.hack())).state.units.length;
  console.log(`hacked: ${units} unit(s)`);
  const res = [];
  let bad = 0;
  for (const [w, h] of VIEWS) {
    await page.setViewportSize({ width: w, height: h });
    await page.waitForTimeout(300);
    // (the list shown: the spell picked away and back)
    await P(() => { const Q = window.__play, s = Q.hack().spell; Q.spell(s === 1 ? 2 : 1); Q.spell(s); });
    await P(() => window.__play.hackCommand(true));
    await page.waitForTimeout(400);
    const r = await P(() => {
      const box = (id) => { const e = document.getElementById(id); if (!e || e.hidden) return null; const b = e.getBoundingClientRect(); return { l: b.left, t: b.top, r: b.right, b: b.bottom }; };
      return { spells: box('spells'), hint: box('herdhint'), speed: box('speed'), text: document.getElementById('herdhint').textContent, shown: !document.getElementById('spells').classList.contains('fade') };
    });
    const meet = (a, b) => !!(a && b) && a.l < b.r && b.l < a.r && a.t < b.b && b.t < a.b;
    const m = meet(r.spells, r.hint) || meet(r.speed, r.hint) || !r.hint || r.hint.l < 0 || r.hint.r > w;
    if (m) bad++;
    res.push(Object.assign({ w, h, meet: m }, r));
    console.log(`${w}x${h}: spells ${JSON.stringify(r.spells)} words ${JSON.stringify(r.hint)} list shown ${r.shown}: ${m ? 'MEET' : 'clear'}`);
    await page.screenshot({ path: path.join(out, `hint-${w}x${h}.png`) });
    await P(() => window.__play.hackCommand(false));
  }
  fs.writeFileSync(path.join(out, 'hint.json'), JSON.stringify(res, null, 1));
  console.log(`hint: ${VIEWS.length - bad} clear, ${bad} meet; page errors: ${JSON.stringify(errs)}`);
  await browser.close();
  process.exit(bad || errs.length ? 1 : 0);
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
