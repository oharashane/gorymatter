// D-211's two-player check: two pages on a server of this build (its own, on PORT), each holding the
// wand (PLAY_WAND=1), on open ground with no horde, no town spiders and no cabs. Each spawns two city
// zombies before them with the spawn spell and casts the herd on them at once; both pages must be told the same
// herds, each player's own by their id. Then both command at once by the mouse alone (D-211's first
// addition: the right button held and dragged into a box round their own, the view held still, then a
// left click on the ground to one side): each herd must head for its own caster's point and never the
// other's; neither caster bitten by their own. Then (D-211's second addition) A's double click on the
// ground has her herd follow her and B's not; A's double click on one of her own lets that one go and
// no other; no page errors.
//   node train/runs/herd/mp2.js [PORT]
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const ROOT = path.resolve(__dirname, '../../..');
const OUT = path.join(ROOT, 'train/runs/herd/mp2');
const PORT = Number(process.argv[2] || 8477);
const BIN = path.join(ROOT, 'target/release/play');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const flat = (a, b) => Math.hypot(a[0] - b[0], a[2] - b[2]);
const results = [];
function check(name, pass, detail) { results.push(pass); console.log(`${pass ? 'PASS' : 'FAIL'} ${name}: ${detail}`); }
fs.mkdirSync(OUT, { recursive: true });
fs.writeFileSync(path.join(OUT, 'settings.json'), JSON.stringify({ settings: { horde: 0, horde_start: 0, spiders: 0, cabs: 0 } }));
let server = null;
function startServer() {
  return new Promise((resolve, reject) => {
    const child = spawn('nice', ['-n', '19', 'taskset', '-c', '0-7', BIN, '--bind', `127.0.0.1:${PORT}`], {
      cwd: ROOT,
      env: Object.assign({}, process.env, { GORYMATTER_STATE: '', GORYMATTER_STATS: '', GORYMATTER_LAPS: '', GORYMATTER_SETTINGS: path.join(OUT, 'settings.json'), PLAY_WAND: '1', PLAY_HORDE: '-', PLAY_SPIDERS: '0', PLAY_START: process.env.START || '-20,150' }),
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    server = child;
    let log = '';
    const timer = setTimeout(() => reject(new Error('the server did not listen in 120 s')), 120000);
    const on = (d) => { log += d; if (log.includes('play: listening')) { clearTimeout(timer); resolve(child); } };
    child.stdout.on('data', on);
    child.stderr.on('data', (d) => { log += d; });
    child.log = () => log;
  });
}
(async () => {
  let browser = null;
  const extra = [];
  try {
    await startServer();
    extra.length = 0;
    browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
    // (each player a browser of their own: a second page in one browser is a background tab, its
    // frames held back, its camera not turned to where it looks)
    const browsers = [browser];
    const open = async (name, colour) => {
      const b = browsers.length === 1 && browsers[0].used ? await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] }) : browsers[0];
      if (b !== browsers[0]) { browsers.push(b); extra.push(b); }
      browsers[0].used = true;
      const page = await b.newPage({ viewport: { width: 960, height: 540 } });
      await page.addInitScript(([n, c]) => { try { localStorage.setItem('gm-name', n); localStorage.setItem('gm-colour', c); } catch (e) {} }, [name, colour]);
      page.errs = [];
      page.on('pageerror', (e) => page.errs.push(e.message));
      await page.goto(`http://127.0.0.1:${PORT}/`);
      await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
      await page.evaluate(() => { document.getElementById('lock').hidden = true; window.__play.sunPin(1); });
      page.P = (f, a) => page.evaluate(f, a);
      page.frames = () => page.P(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
      page.key = (c) => page.P((code) => { window.dispatchEvent(new KeyboardEvent('keydown', { code })); window.dispatchEvent(new KeyboardEvent('keyup', { code })); }, c);
      return page;
    };
    const A = await open('Ann', '#ff5fb0'), B = await open('Bo', '#38f2ff');
    await sleep(2500);
    const ids = { A: await A.P(() => window.__play.you()), B: await B.P(() => window.__play.you()) };
    // each looks their own way (A west, B east), spawns two city zombies 9 and 11 m out, and casts the herd
    const ways = { A: -1, B: 1 };
    // (first B walks 4 s east, about 17 m: both start on one spot, and a held zombie is drawn off by
    // someone not its caster it sees or hears near, berserk now, so A's ran at B beside A and bit her,
    // D-211's first addition; west of the start A met a wall)
    await B.P((y) => { window.__play.setYaw(y); window.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyW' })); }, -Math.PI / 2);
    await sleep(4000);
    await B.P(() => window.dispatchEvent(new KeyboardEvent('keyup', { code: 'KeyW' })));
    await sleep(500);
    const spots = {};
    for (const [L, p] of [['A', A], ['B', B]]) {
      const me = await p.P(() => window.__play.me().feet);
      spots[L] = [me[0] + ways[L] * 10, me[1], me[2]];
      await p.key('Digit6');
      await p.P(() => window.__play.spellSet(1));
      await p.P(() => window.__play.spawnPick('city-zombie'));
      // (each spawn tried up to three times, a little further out each time; B's both on the side
      // nearer z = 148: the other side of her spot, east of the start, said "aim at the ground or a
      // surface" each time)
      for (const off of (L === 'A' ? [-1.2, 1.2] : [-1.2, -3.6])) {
        for (let t = 0; t < 3; t++) {
          const had = (await p.P(() => window.__play.spells().mine)).spawned || 0;
          await p.P((a) => window.__play.lookAt(a), [spots[L][0] + ways[L] * t, spots[L][1], spots[L][2] + off * (1 + t)]);
          await sleep(150);
          await p.P(() => window.__play.click());
          // (clear of the casts' gap, 0.5 s of the server's time, with the server slower than real
          // time under load: 0.6 s spawned one of the two)
          await sleep(1500);
          const said = await p.P(() => window.__play.spells().mine);
          console.log(`${L} spawn at ${off}, try ${t}: ${JSON.stringify(said)}`);
          if ((said.spawned || 0) > had) break;
        }
      }
      // (the herd at once, before they are berserk: spawned, they run at whoever they see 2 s on)
      await p.P(() => window.__play.spellSet(5));
      // (at the zombies themselves: the look meets the first, the circle about where it meets)
      // (a smart one shakes a cast off two times in three: cast again until all are taken)
      // (16 tries: a smart one shook off five casts running in one run, and free, it bit both)
      for (let i = 0; i < 16; i++) {
        const left = (await p.P((a) => window.__play.zombiesNear(a, 15), spots[L])).filter((z) => z.held === null);
        console.log(`${L} try ${i}: not yet held ${JSON.stringify(left.map((z) => [z.z, z.at.map((v) => +v.toFixed(1))]))}`);
        if (!left.length) break;
        await p.P((a) => window.__play.lookAt(a), left[0].at);
        await sleep(150);
        // (the left button with the herd picked: the cast on zombies not yours)
        await p.P(() => { window.__play.wandLeft(true); window.__play.wandLeft(false); });
        await sleep(600);
      }
      console.log(`${L}: the cast said ${JSON.stringify(await p.P(() => window.__play.spells().mine))}; holds ${JSON.stringify((await p.P(() => window.__play.herds())).mine)}`);
      // (then a left click on the ground 8 m out their way, so the herd stands clear of its caster
      // for the box: spawned, they ran at their caster before they were taken)
      const me2 = await p.P(() => window.__play.me().feet);
      await p.P((a) => window.__play.lookAt(a), [me2[0] + ways[L] * 8, me2[1], me2[2]]);
      await sleep(150);
      await p.P(() => { window.__play.wandLeft(true); window.__play.wandLeft(false); });

    }
    // (6 s for the herds to get there, and up to 20 s more till each caster's pair stands within 4 m
    // of each other: one that fell gets up and walks the rest of the way, D-211's second addition, and
    // a pair 7 m apart, one still by its caster's feet, did not fit the box)
    await sleep(6000);
    for (let t = 0; t < 20; t++) {
      let apart = 0;
      for (const p of [A, B]) {
        const mine = (await p.P(() => window.__play.herds())).mine;
        const at = []; for (const z of mine) { const a = await p.P((x) => window.__play.herdAt(x), z); if (a) at.push(a); }
        if (at.length === 2) apart = Math.max(apart, flat(at[0], at[1]));
      }
      if (apart < 4) break;
      await sleep(1000);
    }
    const hA = await A.P(() => window.__play.herds()), hB = await B.P(() => window.__play.herds());
    const same = JSON.stringify(hA.held.map((h) => [h[0], h[1]])) === JSON.stringify(hB.held.map((h) => [h[0], h[1]]));
    check('herd: each caster holds their own two, both pages told the same', hA.mine.length === 2 && hB.mine.length === 2 && same && hA.mine.every((s) => !hB.mine.includes(s)),
      `A holds ${JSON.stringify(hA.mine)}, B ${JSON.stringify(hB.mine)}; the herds A sees ${JSON.stringify(hA.held.map((h) => [h[0], h[1]]))}, B sees ${JSON.stringify(hB.held.map((h) => [h[0], h[1]]))} (ids A ${ids.A}, B ${ids.B})`);
    const hA_B = { A: hA.mine, B: hB.mine };
    // both command at once: the right held and dragged into a box round their own, then a left click
    // on the ground 8 m to their side
    const goal = {};
    await Promise.all([['A', A], ['B', B]].map(async ([L, p]) => {
      const me = await p.P(() => window.__play.me().feet);
      goal[L] = [me[0] + ways[L] * 10, me[1], me[2] - 8];
      // (the crosshair turned to the box's top left corner round the pair as the screen shows them,
      // then the right held and the mouse moved to its bottom right)
      const pair = async () => { const out = []; for (const z of hA_B[L]) { const a = await p.P((x) => window.__play.herdAt(x), z); if (a) out.push(await p.P((q) => window.__play.herdProject(q), [a[0], a[1] + 0.3, a[2]])); } return out; };
      // (at the pair where they stand now: spawned, they ran at their caster before they were taken)
      const at3 = []; for (const z of hA_B[L]) { const a = await p.P((x) => window.__play.herdAt(x), z); if (a) at3.push(a); }
      const mid3 = [0, 1, 2].map((k) => at3.reduce((a, q) => a + q[k], 0) / Math.max(1, at3.length));
      await p.P((a) => window.__play.lookAt(a), mid3);
      await p.frames(); await p.frames();
      let v = await pair();
      await p.P(([x, y]) => window.__play.lookScreen(x, y), [Math.min(...v.map((q) => q[0])) - 0.12, Math.max(...v.map((q) => q[1])) + 0.2]);
      await p.frames(); await p.frames();
      const view0 = await p.P(() => window.__play.view());
      v = await pair();
      const c = [Math.max(...v.map((q) => q[0])) + 0.12, Math.min(...v.map((q) => q[1])) - 0.2];
      console.log(`${L} box: the pair at ${JSON.stringify(at3.map((q) => q.map((x) => +x.toFixed(1))))}, on screen ${JSON.stringify(v.map((q) => q.map((x) => +x.toFixed(2))))}, the far corner ${JSON.stringify(c.map((x) => +x.toFixed(2)))}`);
      await p.P(() => window.__play.wandRight(true));
      for (let i = 0; i < 8; i++) await p.P(([x, y]) => window.__play.wandMouse(x, y), [c[0] * 960 / 2 / 8, -c[1] * 540 / 2 / 8]);
      p.drag = await p.P(() => window.__play.herds().drag);
      p.still = JSON.stringify(view0) === JSON.stringify(await p.P(() => window.__play.view()));
      p.sel = (await p.P(() => window.__play.wandRight(false))).herdSel;
      await p.frames();
      await p.frames();
      p.outlines = (await p.P(() => window.__play.herds())).outlines;
      await p.P((a) => window.__play.lookAt(a), goal[L]);
      await p.frames();
      await p.P(() => { window.__play.wandLeft(true); window.__play.wandLeft(false); });
      await p.frames();
    }));
    // (a box round where they were: one that has wandered or fallen out of it is not in it)
    const own = (p, h) => p.sel.length >= 1 && p.sel.every((x) => h.mine.includes(x)) && p.outlines >= p.sel.length;
    check('herd: a right drag selects each caster\'s own by a box, outlined, the view held still', own(A, hA) && own(B, hB) && A.drag && B.drag && A.still && B.still,
      `A selected ${JSON.stringify(A.sel)} (${A.outlines} outlines, a drag ${A.drag}, the view still ${A.still}), B ${JSON.stringify(B.sel)} (${B.outlines} outlines, a drag ${B.drag}, the view still ${B.still})`);
    const startAt = {};
    for (const [L, p] of [['A', A], ['B', B]]) { startAt[L] = []; for (const s of p.sel) startAt[L].push(await A.P((x) => window.__play.herdAt(x), s)); }
    await sleep(30000);
    const res = {};
    for (const [L, p] of [['A', A], ['B', B]]) {
      res[L] = [];
      for (let i = 0; i < p.sel.length; i++) {
        const now = await A.P((x) => window.__play.herdAt(x), p.sel[i]);
        const was = startAt[L][i];
        res[L].push(now && was ? { was: flat(was, goal[L]), now: flat(now, goal[L]), other: flat(now, goal[L === 'A' ? 'B' : 'A']) } : null);
      }
    }
    // (each nearer its own caster's point than the other's, and at least half of each 3 m nearer it:
    // one fallen over, getting up, may not have gone on yet)
    const toward = (r) => r.every((x) => x && x.now < x.other) && r.filter((x) => x && x.now < x.was - 3).length * 2 >= r.length;
    check('herd: both sent at once, each herd heads for its own caster\'s point', toward(res.A) && toward(res.B),
      ['A', 'B'].map((L) => `${L}'s: ${res[L].map((x) => x ? `${x.was.toFixed(1)} → ${x.now.toFixed(1)} m from their point (${x.other.toFixed(1)} m from the other's)` : 'gone').join(', ')}`).join('; '));
    const bit = { A: await A.P(() => window.__play.hurt()), B: await B.P(() => window.__play.hurt()) };
    // (by their own: the server's bite line names the zombie and whose herd it is in; a held zombie
    // may be drawn off by someone else it sees near, so bitten by the other's is no fault here)
    const log = server.log();
    const byOwn = (L) => new RegExp(`player ${ids[L]} bitten by a zombie's mouth.*\\(player ${ids[L]}'s herd\\)`).test(log);
    const bites = log.split('\n').filter((l) => / bitten by a zombie's mouth/.test(l)).map((l) => l.replace(/^play: /, '').replace(/, its head on them [0-9.]+ s/, ''));
    check('herd: neither caster bitten by their own', !byOwn('A') && !byOwn('B'), `A hurt ${bit.A}, B hurt ${bit.B}; the bites ${JSON.stringify(bites.slice(0, 4))}`);
    // A's double click on the ground before her (two presses at once, the same aim): her herd follows,
    // B's keeps its order
    const meA = await A.P(() => window.__play.me().feet);
    await A.P((a) => window.__play.lookAt(a), [meA[0], meA[1], meA[2] - 6]);
    await A.frames();
    await A.P(() => { window.__play.wandRight(true); window.__play.wandRight(false); }); // (the selection cleared: all hers)
    await A.P(() => { window.__play.wandLeft(true); window.__play.wandLeft(false); window.__play.wandLeft(true); window.__play.wandLeft(false); });
    await sleep(1500);
    const orderOf = (h, s) => (h.held.find((x) => x[0] === s) || [])[2];
    const fA = await A.P(() => window.__play.herds()), fB = await B.P(() => window.__play.herds());
    const followed = hA_B.A.filter((s) => fA.mine.includes(s)).map((s) => orderOf(fA, s));
    const bOrders = hA_B.B.filter((s) => fB.mine.includes(s)).map((s) => orderOf(fB, s));
    check('herd: A\'s double click on the ground, her herd follows her, B\'s does not', followed.length >= 1 && followed.every((o) => o === 'follow') && bOrders.every((o) => o !== 'follow'),
      `A's ${JSON.stringify(followed)}, B's ${JSON.stringify(bOrders)}`);
    // A's double click on one of her own (the crosshair on it as the page finds it): it alone let go
    await sleep(6000);
    let target = null, on = null;
    for (let t = 0; t < 20 && !target; t++) {
      const mine = (await A.P(() => window.__play.herds())).mine;
      for (const s of mine) {
        const a = await A.P((x) => window.__play.herdAt(x), s);
        if (!a) continue;
        await A.P((q) => window.__play.lookAt(q), [a[0], a[1] + 0.2, a[2]]);
        await A.frames(); await A.frames();
        on = await A.P(() => window.__play.wandOwn());
        if (on === 'z' + s) { target = s; break; }
      }
      if (!target) await sleep(300);
    }
    const before = (await A.P(() => window.__play.herds())).mine;
    if (target) await A.P(() => { window.__play.wandLeft(true); window.__play.wandLeft(false); window.__play.wandLeft(true); window.__play.wandLeft(false); });
    await sleep(1500);
    const after = (await A.P(() => window.__play.herds())).mine;
    check('herd: A\'s double click on one of her own lets it go and no other', !!target && !after.includes(target) && before.filter((s) => s !== target).every((s) => after.includes(s)),
      `aimed at ${target} (the crosshair on ${on}); hers before ${JSON.stringify(before)}, after ${JSON.stringify(after)}`);
    const errs = [...A.errs.map((e) => `A: ${e}`), ...B.errs.map((e) => `B: ${e}`)];
    check('herd: no page errors', !errs.length, errs.length ? errs.slice(0, 4).join(' | ') : 'none');
    await A.screenshot({ path: path.join(OUT, 'a.png') });
    await B.screenshot({ path: path.join(OUT, 'b.png') });
  } catch (e) {
    check('run', false, e.stack || String(e));
  } finally {
    if (browser) await browser.close().catch(() => null);
    for (const b of extra) await b.close().catch(() => null);
    try { if (server) fs.writeFileSync(path.join(OUT, 'server.log'), server.log()); } catch (_) { /* only for looking into */ }
    if (server) { server.kill('SIGTERM'); await sleep(1500); try { server.kill('SIGKILL'); } catch (_) { /* gone */ } }
  }
  const bad = results.filter((r) => !r).length;
  console.log(`herd mp: ${results.length - bad} passed, ${bad} failed`);
  process.exit(bad ? 1 : 0);
})();
