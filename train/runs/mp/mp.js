// D-161: multiplayer end to end. The owner, 2026-11-12: "do we have tests around multiplayer?
// interacting, seeing updates, seeing players move correctly, seeing other players drive, being in
// a car driven by others, etc?"
//
//   node train/runs/mp/mp.js [PORT]        (PORT 8450 unless given; the server is started here)
//
// Starts a server of this build (target/release/play, no state folder), then three players, each the
// real page in its own headless Chromium context (three devices: no cookie or storage shared), each
// joining under its own name: Ann (A) and Bo (B) beside the parked sedan nearest the start, Cy (C) at
// the dealership's terminal; then D ("Dee"), a raw socket client (proto.js) that draws nothing and is
// the reference for what the server sent and when. From each one's own point of view it checks that
// they see each other join with their names and colours; Ann, who like everyone joined with no wand
// (D-169), going to the wand machine by the hospital's doors, E on its button, the wand falling into
// its tray and E on it there, the others seeing it fall and then in her hand, and Ann walking back to
// her spot; that Bo's walk is got and drawn as the server had it (the error and the lag measured); Cy
// buying a car in a paint and the others drawing that paint; Ann at the wheel with Bo riding, every
// page drawing the same car pose; Bo then at the wheel backing it out while the others watch; Ann
// shooting Bo (a leg: injured) and cutting him with the sword, Bo dead and starting again; Bo
// leaving, the others seeing him go; and last, a horde climbing out across the town, A, C and D
// getting and drawing every zombie part alike (until then the world has no zombies and no spiders,
// `CALM`: a bite at random is not what this checks, mpflake; nor cybercabs, mpcab). Every wait is in
// the server's own time, so a loaded machine slows it but does not fail it; the timing checks (the
// lag) are waived below 90% of real time. Prints PASS, FAIL or WAIVED for each check with what it
// measured, a last line `mp: N passed, M failed, K waived`, and exits 1 if anything failed. Pictures
// (PNG) and each phase's samples (phase-N.json) into train/runs/mp/out/ (MP_OUT). MP_BIN names
// another server binary, PLAYWRIGHT another playwright.
'use strict';
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');
const { Client } = require('./proto.js');

const ROOT = path.resolve(__dirname, '../../..');
const PORT = Number(process.argv[2] || 8450);
const BIN = process.env.MP_BIN || path.join(ROOT, 'target/release/play');
const OUT = process.env.MP_OUT || path.join(__dirname, 'out');
const PLAYWRIGHT = process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright';
const { chromium } = require(PLAYWRIGHT);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const T0 = Date.now();
const secs = () => ((Date.now() - T0) / 1000).toFixed(1);

// ---------------------------------------------------------------- results
const results = [];
// `pass` true, false or 'waived'
function check(name, pass, detail) {
  const word = pass === 'waived' ? 'WAIVED' : pass ? 'PASS' : 'FAIL';
  results.push({ name, word, detail });
  console.log(`${word} ${name}: ${detail}`);
}
function note(s) { console.log(`  [${secs()} s] ${s}`); }
// A check of timing (the lag, how far behind): held only while the server kept real time. On a
// loaded machine (the server below `REAL` of real time, its snapshots as slow) a miss is waived,
// said so, and counted apart; the checks of what is seen hold whatever the speed.
const REAL = 0.9;
function timed(name, speed, pass, detail) {
  const slow = speed < REAL ? ` (the server at ${Math.round(speed * 100)}% of real time)` : '';
  check(name, pass ? true : slow ? 'waived' : false, detail + slow);
}

// ---------------------------------------------------------------- numbers
const dist = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
const flat = (a, b) => Math.hypot(a[0] - b[0], a[2] - b[2]);
function stats(xs) {
  const s = xs.filter(Number.isFinite).sort((a, b) => a - b);
  if (!s.length) return { n: 0, med: NaN, p95: NaN, max: NaN };
  const q = (k) => s[Math.min(s.length - 1, Math.floor(k * (s.length - 1)))];
  return { n: s.length, med: q(0.5), p95: q(0.95), max: s[s.length - 1] };
}
const f2 = (x) => (Number.isFinite(x) ? x.toFixed(2) : String(x));
const f3 = (x) => (Number.isFinite(x) ? x.toFixed(3) : String(x));
const ms = (x) => (Number.isFinite(x) ? `${Math.round(x)} ms` : String(x));
// a series of [t, value...] sorted by t: the value at t, linearly between its neighbours
function at(series, t) {
  if (!series.length || t < series[0][0] || t > series[series.length - 1][0]) return null;
  let lo = 0, hi = series.length - 1;
  while (hi - lo > 1) { const m = (lo + hi) >> 1; if (series[m][0] <= t) lo = m; else hi = m; }
  const a = series[lo], b = series[hi];
  const k = b[0] > a[0] ? (t - a[0]) / (b[0] - a[0]) : 0;
  return a.slice(1).map((v, i) => v + (b[i + 1] - v) * k);
}
// a quaternion's angle from another, degrees
// (each made unit first: a turn found between two snapshots by `at` is a straight blend of their
// quaternions, short of unit by up to the cosine of a quarter of the turn between them; held against
// the page's slerp unnormalised, a car turning 30 degrees a second read as half a degree off, D-161's
// mpfix)
function qdeg(a, b) {
  const n = (q) => Math.hypot(q[0], q[1], q[2], q[3]) || 1;
  const d = Math.abs(a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]) / (n(a) * n(b));
  return (2 * Math.acos(Math.min(1, d)) * 180) / Math.PI;
}

// ---------------------------------------------------------------- the server
let server = null;
// The world's settings for the check: no zombies at the start or kept (none climb out after), no
// spiders. A zombie climbing out after the reversing car had run down others hunted Ann while she
// stood by the dealership's wall and bit her: she started again at the start with no gun and no
// wand, and the fight, its shot, its cut and Bo's death, could not happen (mpflake). What is
// checked here is the players and the network; a bite by chance is not. What the horde covered,
// its bodies got and drawn alike under the load of a crowd, has its own phase, last.
// (and no cybercabs: a player standing in the street looking at a free one for a second hails it
// (D-148), and B retrying the sedan's door with its view on the handle hailed one that came to the
// kerb beside it and shoved the car away, three drives of eleven on a busy machine, 2026-11-20)
const CALM = { horde: 0, horde_start: 0, spiders: 0, cabs: 0 };
// the settings file, written whole and moved into place (the server reads it again when it changes)
function writeSettings(set) {
  fs.mkdirSync(OUT, { recursive: true });
  const file = path.join(OUT, 'settings.json');
  fs.writeFileSync(file + '.tmp', JSON.stringify({ settings: set }));
  fs.renameSync(file + '.tmp', file);
  return file;
}
function startServer(env) {
  const settings = writeSettings(CALM);
  return new Promise((resolve, reject) => {
    const child = spawn('nice', ['-n', '19', 'taskset', '-c', '0-7', BIN, '--bind', `127.0.0.1:${PORT}`], {
      cwd: ROOT,
      // (no state folder: deaths, laps and stats in memory only; the settings, `CALM`, from the
      // run's folder)
      env: Object.assign({}, process.env, { GORYMATTER_STATE: '', GORYMATTER_STATS: '', GORYMATTER_LAPS: '', GORYMATTER_SETTINGS: settings }, env),
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    server = child;
    let log = '';
    const timer = setTimeout(() => reject(new Error('the server did not listen in 120 s')), 120000);
    const on = (d) => {
      log += d;
      if (log.includes('play: listening')) { clearTimeout(timer); resolve(child); }
    };
    child.stdout.on('data', on);
    child.stderr.on('data', (d) => { log += d; });
    child.on('exit', (c) => { if (server === child) server = null; clearTimeout(timer); if (!log.includes('play: listening')) reject(new Error(`the server stopped (${c}): ${log.slice(-400)}`)); });
    child.log = () => log;
  });
}
function stopServer() {
  if (!server) return Promise.resolve();
  const s = server;
  return new Promise((resolve) => { s.once('exit', resolve); s.kill('SIGTERM'); setTimeout(() => { try { s.kill('SIGKILL'); } catch (_) { /* gone */ } }, 3000); });
}

// ---------------------------------------------------------------- where the players start
// The parked sedan nearest the start (the town's own: no knob makes it), and three spots: two beside
// its passenger side (its driver's side is against the next car), one at the dealership's terminal.
function rot(q, v) {
  const [x, y, z, w] = q, [vx, vy, vz] = v;
  const ix = w * vx + y * vz - z * vy, iy = w * vy + z * vx - x * vz, iz = w * vz + x * vy - y * vx, iw = -x * vx - y * vy - z * vz;
  return [ix * w + iw * -x + iy * -z - iz * -y, iy * w + iw * -y + iz * -x - ix * -z, iz * w + iw * -z + ix * -y - iy * -x];
}
async function placeEveryone() {
  await startServer({});
  const c = await new Client(PORT, 'probe').open();
  const t1 = Date.now();
  while (!c.snaps.length && Date.now() - t1 < 10000) await sleep(50);
  const city = c.welcome.city, s = c.snaps[0];
  let best = null;
  c.welcome.vehicles.forEach((v, slot) => {
    if (v.model !== 'sedan') return;
    const p = s.poses.get(v.chassis);
    if (!p) return;
    const d = flat(p, city.start);
    if (!best || d < best.d) best = { slot, d, p };
  });
  c.close();
  await stopServer();
  if (!best) throw new Error('no sedan in the town');
  const q = best.p.slice(3);
  const spot = (l) => { const o = rot(q, l); return [best.p[0] + o[0], best.p[2] + o[2]]; };
  // (its right, the passenger's side, is -x in its own frame; it faces +z in its own frame)
  const a = spot([-2.1, 0, 0.5]), b = spot([-1.9, 0, -0.9]), d = spot([-4.5, 0, -7]);
  const k = city.dealer.kiosk, pad = city.dealer.pad;
  const toPad = [pad[0] - k[0], pad[2] - k[2]], n = Math.hypot(toPad[0], toPad[1]);
  const cSpot = [k[0] + (toPad[0] / n) * 1.2, k[2] + (toPad[1] / n) * 1.2];
  note(`the sedan in slot ${best.slot} at (${f2(best.p[0])}, ${f2(best.p[2])}), ${f2(best.d)} m from the start; the dealership's terminal at (${f2(k[0])}, ${f2(k[2])})`);
  return { slot: best.slot, start: [a, b, cSpot, d].map((p) => `${f2(p[0])},${f2(p[1])}`).join(';'), dealer: city.dealer, sedan: best.p };
}

// A point laid out round the hospital's plaza as it stands at home (D-140: the sedan in its bay at
// (-26, 159.5) facing west, heading 270), found in the town the server sent: in the sedan's frame,
// set down where the sedan by the start stands (`placeEveryone`), so it follows the hospital's
// block onto whichever site the town has it (D-180's stage 4b addition).
const HOME_SEDAN = [-26.0, 159.5, 270.0];
function byPlaza(sedan, at) {
  const h = (HOME_SEDAN[2] * Math.PI) / 180;
  const dx = at[0] - HOME_SEDAN[0], dz = at[2] - HOME_SEDAN[1];
  // (the home frame undone: R(-h), x' = x cos h - z sin h, z' = x sin h + z cos h)
  const local = [dx * Math.cos(h) - dz * Math.sin(h), 0, dx * Math.sin(h) + dz * Math.cos(h)];
  const o = rot(sedan.slice(3), local);
  return [sedan[0] + o[0], 0, sedan[2] + o[2]];
}

// ---------------------------------------------------------------- in each page
// Installed in every page once it plays: each snapshot as it arrives (its server time, every
// player's record and the poses of the objects followed), each frame as drawn (the render time,
// every player as drawn, the followed objects' poses as drawn, the followed players' pelvises and
// feet), and each event.
function sampler() {
  if (window.__mp) return;
  const P = window.__play;
  const mp = (window.__mp = { on: false, frames: [], recv: [], ev: [], track: [], who: [] });
  // (mpflake diag: the whole event for shots, strikes and cuts)
  const process_raw = (e) => (e && (e.k === 'shot' || e.k === 'strike' || e.k === 'cut' || e.k === 'swing') ? JSON.stringify(e).slice(0, 400) : undefined);
  const rec = (ps) => ps.map((p) => [p.id, p.mode, p.veh, p.feet[0], p.feet[1], p.feet[2], p.kmh]);
  P.tap((s) => {
    if (!mp.on) return;
    mp.recv.push({ w: Date.now(), t: s.t, ps: rec(s.players), cars: mp.track.map((id) => { const a = s.poses.get(id); return a ? Array.from(a) : null; }) });
  }, (e) => {
    try { mp.ev.push({ w: Date.now(), k: e.k, player: e.player, zone: e.zone, raw: process_raw(e) }); } catch (_) { /* none */ }
  });
  const frame = () => {
    requestAnimationFrame(frame);
    const rt = P.renderT();
    if (!mp.on || rt === null) return;
    mp.frames.push({
      w: Date.now(), rt, nt: P.serverT(),
      ps: P.players().map((p) => [p.id, p.mode, p.veh, p.feet[0], p.feet[1], p.feet[2]]),
      cars: mp.track.map((id) => P.drawnPose(id)),
      body: mp.who.map((w) => [P.part(w, 'pelvis'), P.part(w, 'foot_l'), P.part(w, 'foot_r')]),
      eye: (() => { const me = P.me(); return me && me.eye != null && me.eye !== 65535 ? P.drawnPose(me.eye) : null; })(),
      cam: P.camPos(),
    });
  };
  requestAnimationFrame(frame);
}

class Player {
  constructor(label, name, colour) { this.label = label; this.name = name; this.colour = colour; }

  async open(browser) {
    this.context = await browser.newContext({ viewport: { width: 640, height: 360 } });
    this.page = await this.context.newPage();
    this.errors = [];
    this.page.on('pageerror', (e) => this.errors.push(e.message));
    this.page.on('websocket', () => { if (!this.socketAt) this.socketAt = Date.now(); });
    // (the name and colour kept as the page keeps them: it joins under the name at once, D-157's second addition)
    await this.page.addInitScript(([n, c]) => { for (const [k, v] of [['gm-name', n], ['gm-colour', c]]) { try { localStorage.setItem(k, v); } catch (e) { /* none kept */ } document.cookie = `${k}=${encodeURIComponent(v)}; path=/; max-age=86400; SameSite=Lax`; } }, [this.name, this.colour]);
    await this.page.goto(`http://127.0.0.1:${PORT}/`);
    await this.page.waitForFunction(() => window.__play && window.__play.you && window.__play.you() > 0, null, { timeout: 120000 });
    this.welcomed = Date.now();
    this.id = await this.ev(() => window.__play.you());
    return this;
  }

  async ready() {
    await this.page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 180000 });
    await this.page.evaluate(sampler);
    await this.start();
    await this.ev(([n, c]) => { document.getElementById('lock').hidden = true; window.__play.setName(n, c); }, [this.name, this.colour]);
  }

  ev(f, arg) { return this.page.evaluate(f, arg); }
  // start sampling: the objects and players followed
  async start(track = [], who = []) { await this.ev(([t, w]) => { const m = window.__mp; m.frames = []; m.recv = []; m.ev = []; m.track = t; m.who = w; m.on = true; }, [track, who]); }
  async stop() { const d = await this.ev(() => { const m = window.__mp; m.on = false; const d = { frames: m.frames, recv: m.recv, ev: m.ev }; m.frames = []; m.recv = []; return d; }); return d; }
  me() { return this.ev(() => { const q = window.__play.me(); return q ? { id: q.id, mode: q.mode, veh: q.veh, feet: q.feet, rpm: q.rpm, kmh: q.kmh, act: q.act } : null; }); }
  mode() { return this.ev(() => window.__play.mode()); }
  keys(add, del = []) { return this.ev(([a, d]) => { const k = window.__play.keys; for (const x of d) k.delete(x); for (const x of a) k.add(x); }, [add, del]); }
  // the run (D-190): W tapped, then pressed again 120 ms later and held, by the page's own key
  // events; whether the page took it as a run
  // (a page busy on a loaded machine can run its 60 ms timers late: two presses that its own clock
  // had more than 300 ms apart were not a double tap (the page's `SPRINT_TAP` is 350 ms), and the
  // tap is made again, up to three times; a fair double tap not taken is not, mpflake)
  run() {
    return this.ev(async () => {
      const t = (type) => window.dispatchEvent(new KeyboardEvent(type, { code: 'KeyW' }));
      for (let i = 0; i < 3; i++) {
        const t0 = performance.now();
        t('keydown'); await new Promise((r) => setTimeout(r, 60)); t('keyup');
        await new Promise((r) => setTimeout(r, 60));
        const gap = performance.now() - t0;
        t('keydown');
        (window.__mpRun = window.__mpRun || []).push({ gap: Math.round(gap), took: window.__play.sprinting(), mode: window.__play.mode(), shop: window.__play.shopOpen(), kits: window.__play.kitsOpen(), court: window.__play.courtOpen() });
        if (window.__play.sprinting() || gap <= 300) return window.__play.sprinting();
        t('keyup'); await new Promise((r) => setTimeout(r, 400));
      }
      return window.__play.sprinting();
    });
  }
  // from a run to a walk: W let go a moment (the run ends) and pressed again, once
  walkOn() {
    return this.ev(async () => {
      window.dispatchEvent(new KeyboardEvent('keyup', { code: 'KeyW' }));
      await new Promise((r) => setTimeout(r, 80));
      window.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyW' }));
      return window.__play.sprinting();
    });
  }
  async shot(file, cam) {
    fs.mkdirSync(OUT, { recursive: true });
    if (cam) await this.ev((c) => window.__play.cam(c), cam);
    await sleep(cam ? 300 : 50);
    await this.page.screenshot({ path: path.join(OUT, file) });
    if (cam) await this.ev(() => window.__play.cam(null));
    return path.join(OUT, file);
  }
  close() { return this.context.close(); }
}

// ---------------------------------------------------------------- what is checked from the samples
// The reference is D, a raw socket client (`proto.js`) that draws nothing: what it heard and when is
// what the server sent and when. Each page's arrivals must agree with it to the bit at every tick
// (the same bytes go to everyone); each frame a page drew is held against D's record at that
// frame's render time (what it should show), against D's latest record at that moment (how far
// behind the truth the drawing is), and its render time against when D heard of it (the lag).
// D's snapshots between two wall times, as a page's arrivals are kept (poses carried forward: a
// snapshot has only what moved, D-25).
function refFrom(client, w0, w1, track) {
  const last = new Map(), out = [];
  for (const s of client.snaps) {
    for (const id of track) { const a = s.poses.get(id); if (a) last.set(id, a); }
    if (s.at < w0 || s.at > w1) continue;
    out.push({ w: s.at, t: s.t, ps: s.players.map((p) => [p.id, p.mode, p.veh, p.feet[0], p.feet[1], p.feet[2], p.kmh]), cars: track.map((id) => last.get(id) || null), sent: track.map((id) => s.poses.has(id)) });
  }
  return out;
}
function seriesOf(recv, id) {
  const s = [];
  for (const r of recv) { const p = r.ps.find((x) => x[0] === id); if (p) s.push([r.t, p[3], p[4], p[5], p[1], p[2]]); }
  return s;
}
function arrivals(recv) { return recv.map((r) => [r.t, r.w]); }
// the server's speed over D's arrivals: server seconds a wall second
function speedOf(ref) {
  if (ref.length < 2) return 0;
  return (ref[ref.length - 1].t - ref[0].t) / ((ref[ref.length - 1].w - ref[0].w) / 1000);
}
// the records of player `id` a page heard against D's at the same ticks
function sameTicks(recv, ref, id) {
  const byT = new Map(ref.map((r) => [r.t, r]));
  let diff = 0, common = 0;
  const skew = [];
  for (const r of recv) {
    const q = byT.get(r.t);
    if (!q) continue;
    const a = r.ps.find((x) => x[0] === id), b = q.ps.find((x) => x[0] === id);
    if (!a || !b) continue;
    common++;
    // (feet NaN in both: driving, the body in the seat)
    const d = a.slice(3, 6).every(Number.isNaN) && b.slice(3, 6).every(Number.isNaN) ? 0 : dist(a.slice(3, 6), b.slice(3, 6));
    diff = Math.max(diff, Number.isNaN(d) ? Infinity : d, a[1] === b[1] && a[2] === b[2] ? 0 : Infinity);
    skew.push(r.w - q.w);
  }
  return { common, diff, skew: stats(skew), of: recv.length };
}
// how a page drew player `id` (in `mode`) against D
function tracking(watch, ref, id, mode = 0) {
  const truth = seriesOf(ref, id), arr = arrivals(ref);
  const errRt = [], lag = [], errNow = [], pelvis = [], stride = [];
  let i = 0;
  for (const f of watch.frames) {
    const p = f.ps.find((x) => x[0] === id);
    if (!p || p[1] !== mode) continue;
    const drawn = [p[3], p[4], p[5]];
    // (a page draws at its render time, or at the newest snapshot it has when its clock has run
    // past that: a server slower than real time)
    const rt = Math.min(f.rt, f.nt);
    const tr = at(truth, rt);
    if (tr) errRt.push(dist(drawn, tr));
    const heard = at(arr, rt);
    if (heard) lag.push(f.w - heard[0]);
    while (i + 1 < ref.length && ref[i + 1].w <= f.w) i++;
    const last = ref[i] && ref[i].w <= f.w ? ref[i].ps.find((x) => x[0] === id) : null;
    if (last) errNow.push(dist(drawn, last.slice(3, 6)));
    if (f.body && f.body[0] && f.body[0][0]) {
      pelvis.push(flat(f.body[0][0], drawn));
      if (f.body[0][1] && f.body[0][2]) stride.push(flat(f.body[0][1], f.body[0][2]));
    }
  }
  let moved = 0;
  for (let j = 1; j < truth.length; j++) moved += flat([truth[j][1], 0, truth[j][3]], [truth[j - 1][1], 0, truth[j - 1][3]]);
  const st = stats(stride);
  return { errRt: stats(errRt), lag: stats(lag), errNow: stats(errNow), pelvis: stats(pelvis), strideMin: st.n ? Math.min(...stride) : NaN, strideMax: st.max, moved, frames: errRt.length };
}
// how pages drew followed object `k` (a car's chassis) against D, and against each other
function carTracking(pages, ref, k) {
  const truth = [];
  for (const r of ref) if (r.cars[k]) truth.push([r.t, ...r.cars[k]]);
  const arr = arrivals(ref);
  // (at the ticks whose snapshot carried it: one a page missed leaves it where it was sent last)
  const byT = new Map(ref.filter((r) => r.sent[k] && r.cars[k]).map((r) => [r.t, [r.t, ...r.cars[k]]]));
  let tickDiff = 0, common = 0;
  for (const p of pages) for (const r of p.recv) { const q = byT.get(r.t); if (q && r.cars[k]) { common++; for (let j = 0; j < 7; j++) tickDiff = Math.max(tickDiff, Math.abs(r.cars[k][j] - q[j + 1])); } }
  const out = pages.map((p) => {
    const errRt = [], lag = [], degRt = [], errNow = [];
    let i = 0;
    for (const f of p.frames) {
      const c = f.cars[k];
      if (!c) continue;
      const rt = Math.min(f.rt, f.nt);
      const tr = at(truth, rt);
      if (tr) { errRt.push(dist(c, tr)); degRt.push(qdeg(c.slice(3), tr.slice(3))); }
      const h = at(arr, rt);
      if (h) lag.push(f.w - h[0]);
      while (i + 1 < ref.length && ref[i + 1].w <= f.w) i++;
      if (ref[i] && ref[i].w <= f.w && ref[i].cars[k]) errNow.push(dist(c, ref[i].cars[k]));
    }
    return { errRt: stats(errRt), degRt: stats(degRt), lag: stats(lag), errNow: stats(errNow) };
  });
  // the same moment on two pages: the first page's drawn pose against each other's at that wall time
  const between = pages.slice(1).map((p) => {
    const s = p.frames.filter((f) => f.cars[k]).map((f) => [f.w, ...f.cars[k].slice(0, 3)]);
    const d = [];
    for (const f of pages[0].frames) { if (!f.cars[k]) continue; const o = at(s, f.w); if (o) d.push(dist(f.cars[k], o)); }
    return stats(d);
  });
  let moved = 0;
  for (let j = 1; j < truth.length; j++) moved += flat(truth[j].slice(1, 4), truth[j - 1].slice(1, 4));
  return { tickDiff, common, out, between, moved };
}

// ---------------------------------------------------------------- actions
// Into `slot` by its door on `side` (1 the driver's, -1 a passenger's), looked at as a player does:
// the page's own aim at the door until the server's E glow names that door, then E.
async function getIn(p, slot, side, want) {
  const t0 = serverNow(), w0 = Date.now();
  const offsets = [0.2, -0.3, 0.6, -0.7, 0.0, 0.9];
  let tries = 0;
  p.useSeen = [];
  while (serverNow() - t0 < 6 && Date.now() - w0 < 90000) {
    const z = offsets[tries++ % offsets.length];
    await p.ev(([slot, side, z]) => {
      const P = window.__play, v = P.vehicles()[slot], c = v && P.drawnPose(v.chassis);
      if (!c) return;
      // (the door, a little over the seat, in the car's frame turned into the world's)
      const [x, y, zq, w] = c.slice(3), l = [side * 0.95, 0.35, z];
      const ix = w * l[0] + y * l[2] - zq * l[1], iy = w * l[1] + zq * l[0] - x * l[2], iz = w * l[2] + x * l[1] - y * l[0], iw = -x * l[0] - y * l[1] - zq * l[2];
      const o = [ix * w + iw * -x + iy * -zq - iz * -y, iy * w + iw * -y + iz * -x - ix * -zq, iz * w + iw * -zq + ix * -y - iy * -x];
      P.lookAt([c[0] + o[0], c[1] + o[1], c[2] + o[2]]);
    }, [slot, side, z]);
    await waitServer(0.15);
    const u = await p.ev(() => window.__play.eUse());
    p.useSeen.push(JSON.stringify(u));
    // (a shut door first: E opens it, and E again at the open door gets you in, D-172)
    if (u && u.door && u.veh === slot) {
      await p.ev(() => window.__play.press('KeyE'));
      await waitServer(0.4);
      tries--;
      continue;
    }
    if (u && u.k === 'handle' && u.veh === slot && u.side === side) {
      await p.ev(() => window.__play.press('KeyE'));
      // (walked to the doorway and in along a path, D-193: done once its act is over)
      if (await until(2.5, async () => (await p.mode()) === want)) {
        await until(3, async () => { const m = await p.me(); return m && (m.act & 15) !== 12; });
        return Date.now() - w0;
      }
    }
  }
  // (where they stood, in the car's frame (x its left, z its nose), and its speed: for the line)
  p.stood = await p.ev((slot) => {
    const P = window.__play, v = P.vehicles()[slot], c = v && P.drawnPose(v.chassis), me = P.me();
    if (!c || !me) return null;
    const d = [me.feet[0] - c[0], me.feet[1] - c[1], me.feet[2] - c[2]], [x, y, z, w] = c.slice(3);
    const q = [-x, -y, -z, w], ix = q[3] * d[0] + q[1] * d[2] - q[2] * d[1], iy = q[3] * d[1] + q[2] * d[0] - q[0] * d[2], iz = q[3] * d[2] + q[0] * d[1] - q[1] * d[0], iw = -q[0] * d[0] - q[1] * d[1] - q[2] * d[2];
    const l = [ix * q[3] + iw * -q[0] + iy * -q[2] - iz * -q[1], iy * q[3] + iw * -q[1] + iz * -q[0] - ix * -q[2], iz * q[3] + iw * -q[2] + ix * -q[1] - iy * -q[0]];
    return { at: l.map((u) => +u.toFixed(2)), mode: me.mode };
  }, slot);
  return null;
}
// what E was offered while trying, and where they stood (for a failure's line)
const offered = (p) => [...new Set(p.useSeen || [])].slice(0, 4).join(' ') + (p.stood ? `, standing at ${JSON.stringify(p.stood.at)} in the car's frame (mode ${p.stood.mode})` : '');
async function startEngine(p) {
  // (E inside turns it on or off, D-96: pressed only when it is not running)
  await waitServer(0.3);
  const was = await p.me();
  if (was && was.rpm > 300) return was.rpm;
  await p.ev(() => { window.__play.lookIn(0, 0); window.__play.press('KeyE'); });
  const m = await until(4, async () => { const m = await p.me(); return m && m.rpm > 300 ? m : null; });
  return m ? m.rpm : 0;
}
async function drive(p, secs, steer = 0) {
  await p.ev((s) => window.__play.steer(s), steer);
  await p.keys(['KeyW']);
  await waitServer(secs);
  await p.keys(['KeyS'], ['KeyW']);
  await waitServer(0.9);
  await p.keys(['Space'], ['KeyS']);
  await waitServer(0.9);
  await p.keys([], ['Space']);
  await p.ev(() => window.__play.steer(0));
}
// a passenger out by their door (the look toward it, as `leave_by_door`)
async function outByDoor(p, slot) {
  await p.ev((slot) => {
    const P = window.__play, v = P.vehicles()[slot], c = v && P.drawnPose(v.chassis);
    if (!c) return;
    const [x, y, z, w] = c.slice(3);
    const f = [2 * (x * z + w * y), 0, 1 - 2 * (x * x + y * y)];
    P.setView(Math.atan2(-f[0], -f[2]) - 1.2, 0);
    P.press('KeyE');
  }, slot);
  // (the door opened first, then out along a path, D-193)
  return !!(await until(4, async () => (await p.mode()) === 0));
}
// run toward player `id` as drawn until within `near` m, `most` s of the server's at most
// the flat distance between players `a` and `b` in D's latest record (the server's)
function gapOf(a, b) {
  const s = D.last(), x = s && s.players.find((q) => q.id === a), y = s && s.players.find((q) => q.id === b);
  return x && y ? flat(x.feet, y.feet) : Infinity;
}
async function walkTo(p, id, near, most = 15) {
  const t0 = serverNow(), w0 = Date.now();
  const dist = () => p.ev((id) => {
    const P = window.__play, me = P.me(), o = P.players().find((q) => q.id === id);
    if (!me || !o) return Infinity;
    const dx = o.feet[0] - me.feet[0], dz = o.feet[2] - me.feet[2];
    P.setYaw(Math.atan2(-dx, -dz));
    return Math.hypot(dx, dz);
  }, id);
  let d = await dist();
  // (running while far, walking the last 3 m, so as not to run into them; the run is W tapped and
  // held again, D-190)
  let running = d > near + 3;
  const took = running ? await p.run() : (await p.keys(['KeyW']), false);
  // (mpflake diag: every half second of the server's, where D had them and whether the page ran)
  const trail = [], prog = [];
  let lastT = -1, sides = 0;
  while (serverNow() - t0 < most && Date.now() - w0 < most * 20000) {
    d = await dist();
    if (serverNow() - lastT >= 0.5) {
      lastT = serverNow();
      const s = D.last(), a = s && s.players.find((q) => q.id === p.id);
      const pg = await p.ev(() => ({ run: window.__play.sprinting(), w: window.__play.keys.has('KeyW'), mode: window.__play.mode() }));
      trail.push(`${f2(lastT - t0)}s ${a ? `(${f2(a.feet[0])},${f2(a.feet[1])},${f2(a.feet[2])}) ${f2(a.kmh / 3.6)}m/s` : '?'} run ${pg.run} W ${pg.w} m${pg.mode} d ${f2(d)}`);
    }
    if (d < near) break;
    if (running && d < near + 3) { await p.walkOn(); running = false; }
    // (held up: a parked car on the line between them, as the town's jeep in the lot can be,
    // depending on where B's step away took him, mpflake; a step to the side, as a player does,
    // and on: each time the other side)
    const g = gapOf(p.id, id), now = serverNow();
    prog.push([now, g]);
    while (prog.length > 1 && now - prog[1][0] >= 0.6) prog.shift();
    if (now - prog[0][0] >= 0.6 && prog[0][1] - g < 0.4 && g > near + 1) {
      const side = sides++ % 2 ? 'KeyA' : 'KeyD';
      trail.push(`held up at ${f2(g)} m: a step ${side === 'KeyD' ? 'right' : 'left'}`);
      await p.keys([side]);
      await waitServer(0.6);
      await p.keys([], [side]);
      prog.length = 0;
    }
    await sleep(30);
  }
  await p.keys([], ['KeyW']);
  note(`walkTo ${p.label} -> ${id} near ${near}: run taken ${took}; ${trail.join(' | ')}`);
  // (too close, past where a blade or a sight would meet them: a step back)
  if (d < near * 0.7) {
    await p.keys(['KeyS']);
    const t1 = serverNow();
    while (serverNow() - t1 < 2 && (d = await dist()) < near * 0.8) await sleep(30);
    await p.keys([], ['KeyS']);
  }
  return d;
}
// Into `lo` to `hi` m of player `id` by short steps, judged by D's latest records (the server's
// latest, not the page's drawing, 0.1 s behind and more): players passed through each other then,
// and a walk stopped on what the page drew ran a metre on, through them (D-161's mpfix; since D-170
// it would push them). The distance.
async function closeTo(p, id, lo, hi, most = 4) {
  const gap = () => {
    const s = D.last(), a = s && s.players.find((q) => q.id === p.id), b = s && s.players.find((q) => q.id === id);
    return a && b ? flat(a.feet, b.feet) : Infinity;
  };
  const t0 = serverNow();
  let d = gap();
  while (serverNow() - t0 < most && (d < lo || d > hi)) {
    await p.ev((id) => { const P = window.__play, me = P.me(), o = P.players().find((q) => q.id === id); if (me && o) P.setYaw(Math.atan2(-(o.feet[0] - me.feet[0]), -(o.feet[2] - me.feet[2]))); }, id);
    const key = d > hi ? 'KeyW' : 'KeyS';
    await p.keys([key]);
    await waitServer(Math.min(0.25, Math.abs(d - (lo + hi) / 2) / 5));
    await p.keys([], [key]);
    await waitServer(0.25);
    d = gap();
  }
  return d;
}
// To within `near` m of a point by short steps, judged by D's latest record of `p` (D-161's mpfix:
// after the walk out and back, Bo could come back out of the door's reach).
async function stepTo(p, at, near, most = 6) {
  const gap = () => { const s = D.last(), a = s && s.players.find((q) => q.id === p.id); return a ? flat(a.feet, at) : Infinity; };
  const t0 = serverNow();
  let d = gap();
  while (serverNow() - t0 < most && d > near) {
    await p.ev((at) => { const P = window.__play, me = P.me(); if (me) P.setYaw(Math.atan2(-(at[0] - me.feet[0]), -(at[2] - me.feet[2]))); }, at);
    await p.keys(['KeyW']);
    await waitServer(Math.min(0.25, d / 6));
    await p.keys([], ['KeyW']);
    await waitServer(0.2);
    d = gap();
  }
  return d;
}
// Run to within `near` m of a point (running while more than 3 m off), judged by D's latest record,
// then the last of it by short steps (`stepTo`). The distance.
const runs = [];
async function walkToPoint(p, at, near, most = 25) {
  const gap = () => { const s = D.last(), a = s && s.players.find((q) => q.id === p.id); return a ? flat(a.feet, at) : Infinity; };
  const face = () => p.ev((at) => { const P = window.__play, me = P.me(); if (me) P.setYaw(Math.atan2(-(at[0] - me.feet[0]), -(at[2] - me.feet[2]))); }, at);
  const t0 = serverNow(), w0 = Date.now();
  let d = gap();
  if (d > near + 3) {
    await face();
    // (the run, D-190: what the page took, and the fastest the server had them over 0.3 s or more)
    const took = await p.run();
    const seen = [];
    while (serverNow() - t0 < most && Date.now() - w0 < most * 20000 && (d = gap()) > near + 3) {
      const s = D.last(), a = s && s.players.find((q) => q.id === p.id);
      if (a && (!seen.length || s.t > seen[seen.length - 1][0])) seen.push([s.t, a.feet]);
      await face();
      await sleep(40);
    }
    await p.keys([], ['KeyW']);
    let fastest = 0;
    for (let i = 0, j = 0; i < seen.length; i++) {
      while (j < i && seen[i][0] - seen[j + 1][0] >= 0.3) j++;
      const dt = seen[i][0] - seen[j][0];
      if (dt >= 0.3) fastest = Math.max(fastest, flat(seen[i][1], seen[j][1]) / dt);
    }
    runs.push({ took, fastest, span: seen.length ? seen[seen.length - 1][0] - seen[0][0] : 0 });
    note(`the run's taps on ${p.label}'s page: ${JSON.stringify(await p.ev(() => { const r = window.__mpRun || []; window.__mpRun = []; return r; }))}`);
    await waitServer(0.4);
  }
  return stepTo(p, at, near, 8);
}
// The wand machine by the hospital (D-169) as page `p` draws it: its button and the middle of its tray
// in the world (its frame: x to its right as you face it, y up, z out of its face; the server's
// `wands::BUTTON` and `TRAY`), and where to stand, `out` m before its face.
function machineAt(p, out) {
  return p.ev((out) => {
    const o = window.__play.wandMachine();
    if (!o) return null;
    const [x, y, z, w] = o.slice(3);
    const rot = (l) => { const ix = w * l[0] + y * l[2] - z * l[1], iy = w * l[1] + z * l[0] - x * l[2], iz = w * l[2] + x * l[1] - y * l[0], iw = -x * l[0] - y * l[1] - z * l[2]; return [o[0] + ix * w + iw * -x + iy * -z - iz * -y, o[1] + iy * w + iw * -y + iz * -x - ix * -z, o[2] + iz * w + iw * -z + ix * -y - iy * -x]; };
    return { button: rot([0.33, 1.15, 0.03]), tray: rot([0, 0.36, -0.15]), stand: rot([0.1, 0, out]) };
  }, out);
}
// a point in car `slot`'s frame (x its left, z its nose), in the world's, as page `p` draws the car
function carPoint(p, slot, l) {
  return p.ev(([slot, l]) => {
    const P = window.__play, v = P.vehicles()[slot], c = v && P.drawnPose(v.chassis);
    if (!c) return null;
    const [x, y, z, w] = c.slice(3);
    const ix = w * l[0] + y * l[2] - z * l[1], iy = w * l[1] + z * l[0] - x * l[2], iz = w * l[2] + x * l[1] - y * l[0], iw = -x * l[0] - y * l[1] - z * l[2];
    return [c[0] + ix * w + iw * -x + iy * -z - iz * -y, c[1] + iy * w + iw * -y + iz * -x - ix * -z, c[2] + iz * w + iw * -z + ix * -y - iy * -x];
  }, [slot, l]);
}
// the look from this page's eye at player `id`'s part as drawn
function lookAtPart(p, id, part) {
  return p.ev(([id, part]) => { const P = window.__play, at = P.part(id, part); return at ? P.lookAt(at) : null; }, [id, part]);
}
// (mpflake diag) the state of the pvp scene: each page's own record of itself and the other, the
// gun and blade as A's page has them, what A's view meets first (the page's ray), D's latest
// records, the car's chassis and its nearness to the line from A's eye to B, and the events A heard.
const pvpDiags = [];
async function pvpDiag(tag, A, B, chassis, since) {
  const pageOf = (p, other) => p.ev(([other]) => {
    const P = window.__play, me = P.me(), o = P.players().find((q) => q.id === other);
    const cut = (q) => (q ? { id: q.id, mode: q.mode, veh: q.veh, tool: q.tool, slot: q.slot, held: q.held, feet: q.feet.map((v) => +v.toFixed(3)), yaw: q.yaw, pitch: q.pitch } : null);
    const v = P.view(), cam = P.camPos();
    return { me: cut(me), other: cut(o), view: v, cam, hitAt: P.hitAt(v[0], v[1], 40), guns: P.guns(), gun: P.gun(), blade: P.blade(), swordAway: P.swordAway(), hurt: P.hurt(), mode: P.mode(),
      shin: P.part(other, 'shin_l'), chest: P.part(other, 'chest'), lastShot: P.lastShot() };
  }, [other]);
  const a = await pageOf(A, B.id), b = await pageOf(B, A.id);
  const s = D.last();
  const rec = (id) => { const q = s && s.players.find((x) => x.id === id); return q ? JSON.parse(JSON.stringify(q, (k, v) => (typeof v === 'number' ? +v.toFixed(3) : v))) : null; };
  const car = chassis != null ? (() => { for (let i = D.snaps.length - 1; i >= 0; i--) { const p = D.snaps[i].poses.get(chassis); if (p) return Array.from(p).map((v) => +v.toFixed(3)); } return null; })() : null;
  // the car's centre against the segment from A's camera to B's shin as A's page draws them
  let carToLine = null;
  if (car && a.cam && a.shin) {
    const p = a.cam, q = a.shin, d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]], L = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    const t = Math.max(0, Math.min(1, ((car[0] - p[0]) * d[0] + (car[1] - p[1]) * d[1] + (car[2] - p[2]) * d[2]) / L));
    carToLine = +dist(car, [p[0] + d[0] * t, p[1] + d[1] * t, p[2] + d[2] * t]).toFixed(3);
  }
  const hitGap = a.hitAt && a.cam ? +dist(a.hitAt, a.cam).toFixed(3) : null, shinGap = a.shin && a.cam ? +dist(a.shin, a.cam).toFixed(3) : null;
  const evs = (await A.ev(() => window.__mp.ev.slice())).filter((e) => e.w >= since && e.raw);
  const near = [];
  if (tag === 'start' && s) for (const [slot, v] of D.welcome.vehicles.entries()) { let p = null; for (let i = D.snaps.length - 1; i >= 0 && !p; i--) p = D.snaps[i].poses.get(v.chassis); if (p && flat(p, s.players.find((x) => x.id === B.id).feet) < 40) near.push([slot, v.model, +p[0].toFixed(2), +p[2].toFixed(2)]); }
  if (near.length) note(`vehicles within 40 m of B: ${JSON.stringify(near)}`);
  const d = { tag, t: s ? s.t : null, near, A: a, B: b, dA: rec(A.id), dB: rec(B.id), car, carToLine, hitGap, shinGap, evs };
  pvpDiags.push(d);
  note(`diag ${tag}: A mode ${a.mode} tool ${a.me && a.me.tool} slot ${a.me && a.me.slot} at ${JSON.stringify(a.me && a.me.feet)}; B mode ${b.mode} at ${JSON.stringify(b.me && b.me.feet)}; A's view meets something ${hitGap} m off (B's shin ${shinGap} m); the car ${carToLine} m off the line; gun ${JSON.stringify(a.gun)}; blade ${a.blade}; ${evs.length} shot/strike events`);
  try { fs.mkdirSync(OUT, { recursive: true }); fs.writeFileSync(path.join(OUT, 'pvp-diag.json'), JSON.stringify(pvpDiags, null, 1)); } catch (_) { /* none */ }
  return d;
}
// player `id` as this page draws them: [mode, veh, feet]
function drawnPlayer(p, id) {
  return p.ev((id) => { const q = window.__play.players().find((x) => x.id === id); return q ? [q.mode, q.veh, q.feet] : null; }, id);
}

// ---------------------------------------------------------------- the run
let D = null; // the raw socket client
const serverNow = () => (D && D.last() ? D.last().t : 0);
// until the server has stepped `secs` more (its own time: on a loaded machine it runs slow)
async function waitServer(secs, wallMost = 120000) {
  const t0 = serverNow(), w0 = Date.now();
  while (serverNow() - t0 < secs && Date.now() - w0 < wallMost) await sleep(20);
}
// until `f` holds, checked every 100 ms, for `secs` of the server's time at most
async function until(secs, f) {
  const t0 = serverNow(), w0 = Date.now();
  while (serverNow() - t0 < secs && Date.now() - w0 < secs * 1000 * 20 + 10000) { const v = await f(); if (v) return v; await sleep(100); }
  return null;
}
// a phase: every page and D sampled from now until `stop`
let phases = 0;
// (D's reference spans every page's sampling: from a second before the first page starts, as D may
// hear a page's first snapshot a little before the page does, to after the last page stops. Taken
// between the last start and the first stop, on a loaded machine a page started or stopped a second
// or two apart from the others kept snapshots D's reference did not have, and C, stopped last,
// matched 176 of 221, under the check's 80%, mpflake.)
async function phase(pages, track, who) {
  const w0 = Date.now() - 1000;
  for (const p of pages) await p.start(track, who);
  return {
    async stop() {
      const out = [];
      for (const p of pages) out.push(await p.stop());
      const w1 = Date.now();
      const ref = refFrom(D, w0, w1, track);
      // (each phase's samples kept beside the pictures, to look into a failure)
      try { fs.mkdirSync(OUT, { recursive: true }); fs.writeFileSync(path.join(OUT, `phase-${++phases}.json`), JSON.stringify({ labels: pages.map((p) => p.label), track, who, pages: out, ref })); } catch (_) { /* only for looking into */ }
      return { pages: out, ref, speed: speedOf(ref) };
    },
  };
}

(async () => {
  let browser = null;
  const players = [];
  try {
    if (!fs.existsSync(BIN)) throw new Error(`no server binary at ${BIN}: cargo build --release -p play`);
    const where = await placeEveryone();
    await startServer({ PLAY_START: where.start, PLAY_GUNS: 'pistol' });
    note(`server on ${PORT}, players start at ${where.start}`);
    browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
    const A = new Player('A', 'Ann', '#ff5fb0'), B = new Player('B', 'Bo', '#e8731c'), C = new Player('C', 'Cy', '#e8c21c');
    const everyone = [A, B, C];
    // ---- joining: one at a time (the start spots go by order of joining); D, the raw client, last
    for (const p of everyone) { await p.open(browser); players.push(p); await p.ready(); }
    D = await new Client(PORT, 'Dee').open();
    D.id = D.you;
    note(`three pages playing and D on its socket (ids ${A.id}, ${B.id}, ${C.id}, ${D.id})`);
    {
      // each page saw the later ones arrive: the first snapshot with them in it, against when their
      // socket opened (the page's own `websocket` event)
      const firstSeen = (p, id) => p.ev((id) => { const r = window.__mp.recv.find((x) => x.ps.some((q) => q[0] === id)); return r ? r.w : null; }, id);
      const rows = [];
      let ok = true;
      for (const [i, p] of everyone.entries()) for (const o of everyone.slice(i + 1)) {
        const w = await firstSeen(p, o.id);
        ok = ok && w !== null;
        rows.push(`${p.label} saw ${o.label} ${w !== null ? ms(w - o.socketAt) : 'never'}`);
      }
      const dSeen = await until(5, async () => { const r = []; for (const p of everyone) r.push(await firstSeen(p, D.id)); return r.every((x) => x !== null) ? r : null; });
      check('join: everyone sees each one who joins after them', ok && !!dSeen, `${rows.join(', ')} after their socket opened; D (a raw socket) seen by ${dSeen ? dSeen.map((w, i) => `${everyone[i].label} ${ms(w - D.welcome.at)}`).join(', ') : 'not all'} after its welcome`);
      for (const p of everyone) await p.stop();
    }
    // ---- names and colours: each page's (and D's) view of everyone's
    {
      // (a name waits out NAME_GAP, 5 s of the server's, after the made-up one each page sent back)
      const want = (n) => everyone.every((o) => n.names[o.id] === o.name && n.colours[o.id] === o.colour);
      const settled = await until(12, async () => { for (const p of everyone) if (!want(await p.ev(() => window.__play.names()))) return false; const d = D.names(); return d && want(d); });
      await sleep(300);
      for (const p of everyone) {
        const seen = await p.ev(() => { const P = window.__play, ps = P.players(); return Object.assign(P.names(), { drawn: ps.map((q) => q.id), bodies: ps.map((q) => [q.id, P.partId(q.id, 'pelvis') != null]) }); });
        const others = everyone.filter((o) => o !== p);
        const bad = [];
        for (const o of everyone) {
          if (seen.names[o.id] !== o.name) bad.push(`${o.label}'s name ${JSON.stringify(seen.names[o.id])}`);
          if (seen.colours[o.id] !== o.colour) bad.push(`${o.label}'s colour ${seen.colours[o.id]}`);
        }
        for (const o of others) {
          const tag = seen.tags.find((t) => t[0] === o.id);
          if (!tag || tag[1] !== o.name + o.colour) bad.push(`${o.label}'s tag ${tag ? tag[1] : 'none'}`);
          if (!seen.drawn.includes(o.id)) bad.push(`${o.label} not drawn`);
          const body = seen.bodies.find((x) => x[0] === o.id);
          if (!body || !body[1]) bad.push(`${o.label}'s body missing`);
        }
        check(`names: ${p.label} sees everyone's name and colour`, !bad.length, bad.length ? bad.join('; ') : `${others.map((o) => `${o.name} ${o.colour}`).join(', ')}, each tag in that colour over a drawn body`);
      }
      const dn = D.names();
      check('names: D (a raw socket) is told everyone\'s', !!dn && want(dn), dn ? everyone.map((o) => `${dn.names[o.id]} ${dn.colours[o.id]}`).join(', ') : 'no names message');
      void settled;
    }
    // ---- A, who joined with no wand (D-169), fetches one from the machine by the hospital: E on its
    // button, the wand falls into its tray, E on it there; B and C see it fall and then in her hand
    {
      const handOf = (p, id) => p.ev((id) => { const q = window.__play.players().find((x) => x.id === id); return q ? q.tool : null; }, id);
      await A.ev(() => window.__play.slot(2));
      await waitServer(0.4);
      const before = { a: await A.ev(() => window.__play.holdsWand()), b: await handOf(B, A.id), c: await handOf(C, A.id) };
      check('wand: A joined with none (2 picked, nothing in her hand for B and C)', before.a === false && before.b === 0 && before.c === 0, `A's page holds a wand: ${before.a}; B draws code ${before.b} in her hand, C ${before.c}`);
      const m = await machineAt(A, 1.0);
      // (round the plaza's bench and fountain and the canopy's posts)
      const plaza = [[-10.0, 0, 156.5], [-1.5, 0, 162.0]].map((at) => byPlaza(where.sedan, at));
      note(`round the plaza by (${plaza.map((p) => `${f2(p[0])}, ${f2(p[2])}`).join('), (')})`);
      if (m) for (const at of plaza) await walkToPoint(A, at, 0.8);
      const walked = m ? await walkToPoint(A, m.stand, 0.5) : Infinity;
      // (the walk's pace 4.5 m/s, the run's 8: the server's `WALK`, `RUN`; a run the server had for
      // under half a second is too short to measure)
      const measured = runs.filter((r) => r.span >= 0.5);
      check('keys: W tapped and held again runs (D-190)', runs.every((r) => r.took) && measured.length > 0 && measured.every((r) => r.fastest > 6), runs.length ? runs.map((r) => `${r.took ? 'a run' : 'no run'} on the page, ${r.span >= 0.5 ? `at most ${f2(r.fastest)} m/s by the server over ${f2(r.span)} s` : `${f2(r.span)} s of it, too short to measure`}`).join('; ') : 'no run');
      let glow = null, vended = null, seen = {}, taken = null, inHand = {};
      if (m) {
        const t0 = Date.now();
        // (looked at from where her page draws her eyes, once she has come to rest there, and again
        // at each look for the glow, as a player keeps the crosshair on it: looked at once, the
        // moment the walk ended, from where her page drew her eyes a tenth of a second and more
        // behind, the look was 0.3 to 0.4 rad above or below the button, mpflake)
        await waitServer(0.5);
        const usesSeen = new Set();
        glow = await until(2, async () => { await A.ev((b) => window.__play.lookAt(b), m.button); await waitServer(0.1); const u = await A.ev(() => window.__play.eUse()); usesSeen.add(JSON.stringify(u)); return u && u.k === 'switch' ? u : null; });
        if (!glow) {
          // (mpflake diag: what E offered instead, where she stood and looked, what her view meets
          // first against the button)
          const why = await A.ev((b) => { const P = window.__play, me = P.me(), v = P.view(), cam = P.camPos(), hit = P.hitAt(v[0], v[1], 5); const d = (x) => (x ? Math.hypot(x[0] - cam[0], x[1] - cam[1], x[2] - cam[2]) : null); return { feet: me && me.feet, mode: P.mode(), view: v, cam, button: b, toButton: d(b), hitAt: hit, toHit: d(hit) }; }, m.button);
          note(`wand: no glow on the button: E offered ${[...usesSeen].join(' ')}; ${JSON.stringify(why)}`);
          await A.shot('wand-a-no-glow.png', null);
          if (why.feet) await C.shot('wand-c-no-glow.png', [why.feet[0] + 3, why.feet[1] + 2.5, why.feet[2] + 3, why.feet[0], why.feet[1] + 1, why.feet[2]]);
        }
        await A.ev(() => window.__play.press('KeyE'));
        // (each page draws a new wand lying in the tray)
        await until(3, async () => {
          for (const p of [A, B, C]) {
            if (seen[p.label]) continue;
            const lw = await p.ev(() => window.__play.looseWands());
            const near = lw.find((w) => Math.hypot(w.at[0] - m.tray[0], w.at[1] - m.tray[1], w.at[2] - m.tray[2]) < 0.35);
            if (near) seen[p.label] = { ms: Date.now() - t0, at: near.at };
          }
          return seen.A && seen.B && seen.C;
        });
        vended = seen.A || null;
        await waitServer(0.8);
        const g2 = await until(2, async () => { await A.ev((t) => window.__play.lookAt(t), m.tray); await waitServer(0.1); const u = await A.ev(() => window.__play.eUse()); return u && u.k === 'thing' ? u : null; });
        if (g2) {
          const t1 = Date.now();
          await A.ev(() => window.__play.press('KeyE'));
          taken = await until(2, async () => (await A.ev(() => window.__play.holdsWand())) ? Date.now() - t1 : null);
        }
        await A.ev(() => window.__play.slot(3));
        await until(3, async () => {
          for (const p of [B, C]) if (inHand[p.label] === undefined && (await handOf(p, A.id)) === 1 && (await p.ev(() => window.__play.looseWands())).length === 0) inHand[p.label] = Date.now() - t0;
          return inHand.B !== undefined && inHand.C !== undefined;
        });
      }
      check('wand: E on the machine\'s button drops a wand into its tray, everyone sees it', !!glow && !!seen.A && !!seen.B && !!seen.C,
        m ? `A ${f2(walked)} m from her spot before it; the glow on its button ${glow ? 'shown' : 'never shown'}; a wand drawn lying in the tray by A ${seen.A ? ms(seen.A.ms) : 'never'}, B ${seen.B ? ms(seen.B.ms) : 'never'}, C ${seen.C ? ms(seen.C.ms) : 'never'} after the E` : 'no machine drawn by the hospital');
      check('wand: A takes it from the tray; B and C see it in her hand, no longer lying', taken !== null && inHand.B !== undefined && inHand.C !== undefined,
        `A's page told it holds the wand ${taken !== null ? ms(taken) : 'never'} after the E on the tray; B drew her with the gravity wand on 3 and none lying ${inHand.B !== undefined ? ms(inHand.B) : 'never'} after the button's E, C ${inHand.C !== undefined ? ms(inHand.C) : 'never'}`);
      void vended;
      // (and back to her spot beside the sedan, round the plaza's fountain and bench and the canopy's
      // posts: the fight later is where it was before the machine, the fountain never between her and
      // B, D-169's mpfix2)
      const [ax, az] = where.start.split(';')[0].split(',').map(Number);
      for (const at of [[-1.5, 0, 162.0], [-10.0, 0, 156.5]].map((at) => byPlaza(where.sedan, at))) await walkToPoint(A, at, 0.8);
      const home = await walkToPoint(A, [ax, 0, az], 0.4);
      note(`A back ${f2(home)} m from her spot at (${f2(ax)}, ${f2(az)})`);
    }
    // ---- B walks out from the car and back; A and C watch
    {
      await A.ev((id) => { const P = window.__play, o = P.part(id, 'chest'); if (o) P.lookAt(o); }, B.id);
      await B.ev((slot) => { const P = window.__play, c = P.drawnPose(P.vehicles()[slot].chassis); const [x, y, z, w] = c.slice(3); const r = [-(1 - 2 * (y * y + z * z)), -2 * (x * z - w * y)]; P.setView(Math.atan2(-r[0], -r[1]), 0); }, where.slot);
      await waitServer(0.3);
      const ph = await phase(everyone, [], [B.id]);
      await B.keys(['KeyW']);
      await waitServer(1.2);
      await A.ev((id) => { const P = window.__play, o = P.part(id, 'chest'); if (o) P.lookAt(o); }, B.id);
      await A.shot('walk-a-sees-b.png', null);
      await waitServer(1.3);
      await B.keys(['KeyS'], ['KeyW']);
      await waitServer(2.5);
      await B.keys([], ['KeyS']);
      await waitServer(0.5);
      const { pages: [a, b, c], ref, speed } = await ph.stop();
      note(`the walk: the server at ${Math.round(speed * 100)}% of real time, D heard ${ref.length} snapshots`);
      for (const [label, w] of [['A', a], ['B', b], ['C', c]]) {
        const st = sameTicks(w.recv, ref, B.id);
        check(`walk: ${label} gets B's record as D does`, st.common > 0.8 * st.of && st.common > 20 && st.diff === 0, `${st.common} of ${st.of} snapshots matched D's at the tick, largest difference ${st.diff} m; heard ${ms(st.skew.med)} (median, most ${ms(st.skew.max)}) after D`);
      }
      for (const [label, w] of [['A', a], ['C', c]]) {
        const r = tracking(w, ref, B.id, 0);
        check(`walk: ${label} draws B where the server had B`, r.moved > 1 && r.frames > 30 && r.errRt.p95 < 0.02, `B walked ${f2(r.moved)} m; over ${r.frames} frames drawn ${f3(r.errRt.p95)} m (p95, most ${f3(r.errRt.max)}) from B's record at the time shown`);
        // (held to the time behind, as the car's are; the distance behind is that time at his speed,
        // reported: a 0.6 m bar on it, set before a run at real time, was B's walk of 4 m/s and more
        // times the page's own 0.1 s of delay, D-161's mpfix)
        timed(`walk: ${label} draws B soon after`, speed, r.lag.med < 200 && r.lag.p95 < 350, `drawn ${ms(r.lag.med)} (median, p95 ${ms(r.lag.p95)}) after D heard it; ${f2(r.errNow.med)} m (median, p95 ${f2(r.errNow.p95)}, most ${f2(r.errNow.max)}) behind B's latest record`);
        check(`walk: ${label} draws B's body on B, its legs walking`, r.pelvis.n > 30 && r.pelvis.p95 < 0.45 && r.strideMax - r.strideMin > 0.15, `B's pelvis ${f2(r.pelvis.med)} m (median, p95 ${f2(r.pelvis.p95)}) across from B's feet; B's feet apart ${f2(r.strideMin)} to ${f2(r.strideMax)} m`);
      }
    }
    // ---- C buys a sedan in a paint at the dealership; A, B and D see the paint
    {
      const paint = '#1f9f9a';
      await C.ev((p) => window.__play.send({ order: 'build', model: 'sedan', paint: p }), paint);
      const w0 = Date.now();
      const seen = {};
      await until(8, async () => {
        for (const p of everyone) {
          if (seen[p.label]) continue;
          const r = await p.ev(([pad, paint]) => {
            const P = window.__play, vehicles = P.vehicles();
            for (let i = 0; i < vehicles.length; i++) {
              const v = vehicles[i], c = P.drawnPose(v.chassis);
              if (v.model !== 'sedan' || !c || Math.hypot(c[0] - pad[0], c[2] - pad[2]) > 4) continue;
              const hex = new Set();
              for (const id of v.body || []) for (const h of P.objColours(id) || []) hex.add(h);
              return { slot: i, has: hex.has(paint), n: (v.body || []).length };
            }
            return null;
          }, [where.dealer.pad, paint]);
          if (r && r.has) seen[p.label] = { ...r, ms: Date.now() - w0 };
        }
        return seen.A && seen.B && seen.C;
      });
      for (const p of [A, B]) check(`paint: ${p.label} sees C's new car in C's paint`, !!seen[p.label], seen[p.label] ? `the sedan in slot ${seen[p.label].slot} on the pad drawn in ${paint} (among its ${seen[p.label].n} body objects' colours), ${ms(seen[p.label].ms)} after the order` : 'not seen');
      // (D: the objects as sent, the paint in their parts' colours)
      const dAdds = D.messages.filter((m) => m.t === 'objs' && m.at >= w0).flatMap((m) => m.add || []);
      const dPaint = dAdds.filter((o) => JSON.stringify(o.parts).toLowerCase().includes(paint)).length;
      check('paint: D (a raw socket) is sent the painted objects', dPaint > 0, `${dPaint} of the ${dAdds.length} objects sent since the order carry ${paint}`);
      if (seen.B) await B.shot('paint-b-sees-c-car.png', [where.dealer.pad[0] + 5, 3, where.dealer.pad[2] - 6, where.dealer.pad[0], 0.8, where.dealer.pad[2]]);
    }
    // ---- A takes the wheel of the parked sedan, B rides beside A; everyone draws the same car
    const slot = where.slot;
    const chassis = await A.ev((s) => window.__play.vehicles()[s].chassis, slot);
    {
      const inA = await getIn(A, slot, -1, 1);
      check('ride: A gets in at the wheel (by the passenger door, nobody driving)', inA !== null, inA !== null ? `in ${ms(inA)}` : `not in after 6 s of the server's; E offered ${offered(A)}`);
      const rpm = inA !== null ? await startEngine(A) : 0;
      // (Bo back beside its passenger door, wherever his walk out and back left him)
      const bDoor = await carPoint(B, slot, [-1.7, 0, -0.4]);
      const bGap = bDoor ? await stepTo(B, bDoor, 0.4) : null;
      const inB = inA !== null ? await getIn(B, slot, -1, 4) : null;
      check('ride: B gets in beside A', inB !== null, inB !== null ? `in ${ms(inB)}, the engine at ${Math.round(rpm)} rpm (from ${f2(bGap)} m off the spot by his door)` : `not in after 6 s of the server's; E offered ${offered(B)} (${f2(bGap)} m off the spot by his door)`);
      // (each page draws at its render time, eased toward 0.1 s behind the newest snapshot it has,
      // from either side: read once every page's render time, and where it eases to, have passed
      // the first snapshot D had B riding in; read at once, a page could still be drawing him at the
      // door, and one a little ahead of its newest snapshot eases back before it, mpflake)
      const rodeAt = (D.snaps.find((x) => x.players.some((q) => q.id === B.id && q.mode === 4)) || {}).t;
      const caught = rodeAt !== undefined ? await until(1, async () => { for (const p of everyone) { const [rt, nt] = await p.ev(() => [window.__play.renderT(), window.__play.serverT()]); if (rt === null || rt < rodeAt || nt - 0.1 < rodeAt) return false; } return true; }) : null;
      const clocks = [];
      for (const p of everyone) clocks.push(await p.ev(() => [window.__play.renderT(), window.__play.serverT()]));
      note(`ride: D first had B riding at ${f3(rodeAt)} s; the pages caught up ${!!caught}; render and newest times ${clocks.map((c, i) => `${['A', 'B', 'C'][i]} ${f3(c[0])}/${f3(c[1])}`).join(', ')}; D's newest ${f3(serverNow())}`);
      const modes = [];
      for (const p of everyone) modes.push(await p.ev(([a, b]) => { const ps = window.__play.players(); const f = (id) => { const q = ps.find((x) => x.id === id); return q ? [q.mode, q.veh] : null; }; return [f(a), f(b)]; }, [A.id, B.id]));
      const dl = D.last().players, dm = (id) => { const q = dl.find((x) => x.id === id); return q ? [q.mode, q.veh] : null; };
      modes.push([dm(A.id), dm(B.id)]);
      const okModes = modes.every(([a, b]) => a && b && a[0] === 1 && a[1] === slot && b[0] === 4 && b[1] === slot);
      check('ride: every page and D have A driving and B riding in that car', okModes, modes.map((m, i) => `${['A', 'B', 'C', 'D'][i]}: A ${JSON.stringify(m[0])} B ${JSON.stringify(m[1])}`).join('; '));
      const ph = await phase(everyone, [chassis], [A.id, B.id]);
      // (2.5 s of the gas: 4 s took it 30 m, into the dealership's wall, and the crash moved its seats)
      await drive(A, 2.5, 0);
      await waitServer(0.5);
      const { pages: [a, b, c], ref, speed } = await ph.stop();
      // (the pictures once the samples are in, the car stopped with both still in it: taken during
      // the drive, a page's picture and its camera moved held its frames back 0.1 to 0.2 s, its
      // clock fell behind and its car with it, up to 1.5 m from the driver's at 10 m/s, and the
      // check of the same moment failed on what the test had done, mpflake)
      const carAt = await C.ev((id) => { const c = window.__play.drawnPose(id); return c ? c.slice(0, 3) : null; }, chassis);
      if (carAt) await C.shot('ride-c-sees-a-drive-b-ride.png', [carAt[0] + 4, carAt[1] + 2.5, carAt[2] - 7, carAt[0], carAt[1] + 0.5, carAt[2]]);
      await B.shot('ride-b-in-a-car.png', null);
      note(`the ride: the server at ${Math.round(speed * 100)}% of real time`);
      const r = carTracking([a, b, c], ref, 0);
      check('ride: every page gets the car\'s pose as D does at each tick', r.common > 20 && r.tickDiff === 0, `${r.common} snapshots matched, largest difference ${r.tickDiff}`);
      check('ride: each page draws the car where the server had it', r.moved > 3 && r.out.every((o) => o.errRt.n > 30 && o.errRt.p95 < 0.02 && o.degRt.p95 < 0.5),
        `the car went ${f2(r.moved)} m; ${['A', 'B', 'C'].map((l, i) => `${l} ${f3(r.out[i].errRt.p95)} m and ${f2(r.out[i].degRt.p95)} deg (p95) from its pose at the time shown`).join(', ')}`);
      timed('ride: each page draws the car soon after', speed, r.out.every((o) => o.lag.med < 200 && o.lag.p95 < 350),
        `${['A', 'B', 'C'].map((l, i) => `${l} ${ms(r.out[i].lag.med)} (p95 ${ms(r.out[i].lag.p95)}) after D heard it, ${f2(r.out[i].errNow.med)} m behind (p95 ${f2(r.out[i].errNow.p95)})`).join('; ')}`);
      timed('ride: driver, rider and onlooker draw the car alike at the same moment', speed, r.between.every((x) => x.p95 < 0.5), `A against B ${f3(r.between[0].med)} m (median, p95 ${f3(r.between[0].p95)}), A against C ${f3(r.between[1].med)} m (p95 ${f3(r.between[1].p95)})`);
      const camIn = stats(b.frames.filter((f) => f.cars[0] && f.eye).map((f) => dist(f.cam, f.cars[0])));
      const seated = stats(c.frames.filter((f) => f.cars[0] && f.body[0][0] && f.body[1][0]).map((f) => Math.max(dist(f.body[0][0], f.cars[0]), dist(f.body[1][0], f.cars[0]))));
      check('ride: B looks out from the seat, C sees both seated', camIn.n > 30 && camIn.p95 < 2.0 && seated.n > 30 && seated.p95 < 2.0, `B's camera ${f2(camIn.med)} m (median, p95 ${f2(camIn.p95)}, most ${f2(camIn.max)}) from the chassis; C draws A's and B's pelvises ${f2(seated.med)} m (median, p95 ${f2(seated.p95)}, most ${f2(seated.max)}) from it`);
    }
    // ---- A gets out; B gets out and takes the wheel by the same door; B drives, A and C watch
    {
      const dw0 = Date.now();
      await A.ev(() => window.__play.quit());
      // (the door opened first, then out along a path, D-193)
      const aOut = !!(await until(4, async () => (await A.mode()) === 0));
      const bOut = await outByDoor(B, slot);
      await waitServer(0.5);
      const inB = bOut ? await getIn(B, slot, -1, 1) : null;
      check('drive: A gets out, B gets out and takes the wheel', aOut && bOut && inB !== null, `A out ${aOut}, B out ${bOut}, B at the wheel ${inB !== null ? `in ${ms(inB)}` : `no (E offered ${offered(B)})`}`);
      const rpm = inB !== null ? await startEngine(B) : 0;
      // (A's drive ends with the car's nose by the dealership's wall: B backs it out the way it came,
      // C twice from first through neutral into reverse, as the paddles go, D-22)
      for (let i = 0; i < 2; i++) { await B.page.keyboard.press('KeyC'); await waitServer(0.3); }
      const gear = await until(2, async () => { const m = await B.me(); return m && m.gear < 0 ? m.gear : null; });
      await A.ev((id) => { const P = window.__play, c = P.drawnPose(id); if (c) P.lookAt(c); }, chassis);
      const ph = await phase(everyone, [chassis], [B.id]);
      note(`engine ${Math.round(rpm)} rpm, gear ${gear}; B drives`);
      const going = drive(B, 4, 0);
      await waitServer(1.5);
      const dials = await B.ev(() => { const m = window.__play.me(); return m ? { rpm: Math.round(m.rpm), gear: m.gear, kmh: +m.kmh.toFixed(1) } : null; });
      note(`B's dials 1.5 s in: ${JSON.stringify(dials)}`);
      await A.shot('drive-a-sees-b-drive.png', null);
      await going;
      await waitServer(0.5);
      const { pages: [a, b, c], ref, speed } = await ph.stop();
      const r = carTracking([b, a, c], ref, 0);
      check('drive: A and C get B\'s car as D does at each tick', r.common > 20 && r.tickDiff === 0, `${r.common} snapshots matched, largest difference ${r.tickDiff}`);
      check('drive: A and C draw B\'s car where the server had it', r.moved > 3 && r.out.every((o) => o.errRt.n > 30 && o.errRt.p95 < 0.02 && o.degRt.p95 < 0.5),
        `the car went ${f2(r.moved)} m; ${['B', 'A', 'C'].map((l, i) => `${l} ${f3(r.out[i].errRt.p95)} m and ${f2(r.out[i].degRt.p95)} deg (p95)`).join(', ')}`);
      timed('drive: A and C draw B\'s car soon after', speed, r.out.every((o) => o.lag.med < 200 && o.lag.p95 < 350), `${['B', 'A', 'C'].map((l, i) => `${l} ${ms(r.out[i].lag.med)} (p95 ${ms(r.out[i].lag.p95)}), ${f2(r.out[i].errNow.med)} m behind (p95 ${f2(r.out[i].errNow.p95)})`).join('; ')}`);
      const sa = sameTicks(a.recv, ref, B.id);
      const atWheel = a.frames.filter((f) => f.ps.some((q) => q[0] === B.id && q[1] === 1 && q[2] === slot)).length;
      check('drive: A has B at the wheel as D does', sa.common > 20 && sa.diff === 0 && atWheel > 0.9 * a.frames.length, `${sa.common} snapshots matched D's record of B (mode 1, the car's slot) at the tick; A drew B at its wheel in ${atWheel} of ${a.frames.length} frames`);
      // (a cybercab within 5 m of the sedan at any tick of the drive, as D had them: none should be
      // in the world, `CALM`; said so if one ever is, mpcab)
      {
        const cabs = [...D.welcome.vehicles.entries()].filter(([, v]) => v.model === 'cab');
        let near = null;
        for (const x of D.snaps) {
          if (x.at < dw0) continue;
          const car = x.poses.get(chassis);
          if (!car) continue;
          for (const [cs, v] of cabs) {
            const p = x.poses.get(v.chassis);
            if (p && (!near || flat(p, car) < near.d)) near = { d: flat(p, car), slot: cs, at: x.at - dw0 };
          }
        }
        if (near && near.d < 5) note(`CAB NEAR: cab ${near.slot} came within ${f2(near.d)} m of the sedan ${ms(near.at)} into the drive`);
        else note(`no cybercab within 5 m of the sedan during the drive (${cabs.length} in the world${near ? `, the nearest ${f2(near.d)} m` : ''})`);
      }
      await B.ev(() => window.__play.quit());
      // (the door opened first, then out along a path, D-193)
      await until(4, async () => (await B.mode()) === 0);
      await waitServer(0.3);
    }
    // ---- A shoots B in the leg, then cuts him with the sword; B dies and starts again
    {
      const ph = await phase(everyone, [], [B.id]);
      const pw0 = Date.now();
      const dRec = () => D.last().players.find((q) => q.id === B.id) || {};
      const deadYet = () => D.snaps.some((x) => x.at >= pw0 && x.players.some((q) => q.id === B.id && q.mode === 3));
      const outB = (await B.mode()) === 0;
      await pvpDiag('start', A, B, chassis, pw0);
      const deaths = server.log().split('\n').filter((l) => /died|zombie climbed/.test(l));
      if (deaths.length) note(`the server: ${deaths.join(' | ')}`);
      // (mpflake diag: every change of A's and B's mode in D's snapshots, the whole run)
      for (const who of [A, B]) {
        const ch = [];
        let was = null;
        for (const x of D.snaps) { const q = x.players.find((r) => r.id === who.id); const m = q ? `${q.mode}/${q.veh}` : 'gone'; if (m !== was) { ch.push(`${f2(x.t)}s ${m}${q ? ` (${f2(q.feet[0])},${f2(q.feet[2])})` : ''}`); was = m; } }
        note(`modes of ${who.label}: ${ch.join(', ')}`);
      }
      // (B steps away from the car, out in the open, so nothing of it is between them)
      await B.ev((id) => { const P = window.__play, c = P.drawnPose(id), me = P.me(); if (c && me) P.setView(Math.atan2(-(me.feet[0] - c[0]), -(me.feet[2] - c[2])), 0); }, chassis);
      await B.keys(['KeyW']);
      await waitServer(1.5);
      await B.keys([], ['KeyW']);
      await walkTo(A, B.id, 5);
      // (down the sights, as a player aiming at a knee does: from the hip a round goes up to 0.035
      // rad either way of the look (`HIP_SPREAD`), 15 cm at 4 m, and a shin is 10 cm across; a
      // shot from the hip at it could go either way, and did, mpflake)
      await A.ev(() => window.__play.slot(1));
      await A.ev(() => window.__play.aim(true));
      await lookAtPart(A, B.id, 'shin_l');
      await waitServer(1.2); // (the gun's swing settles after the look, and the sights come up)
      const aim = await lookAtPart(A, B.id, 'shin_l');
      await waitServer(0.2);
      await A.shot('pvp-a-aims.png', null);
      const dg = await pvpDiag('aimed', A, B, chassis, pw0);
      if (dg.dA && dg.dB) { const m = [(dg.dA.feet[0] + dg.dB.feet[0]) / 2, (dg.dA.feet[1] + dg.dB.feet[1]) / 2, (dg.dA.feet[2] + dg.dB.feet[2]) / 2]; await C.shot('pvp-c-overhead.png', [m[0] + 0.01, m[1] + 14, m[2] + 0.01, m[0], m[1], m[2]]); await C.shot('pvp-c-side.png', [m[0] + 6, m[1] + 3, m[2] + 6, m[0], m[1] + 0.8, m[2]]); }
      await A.ev(() => window.__play.click());
      await waitServer(0.8);
      await A.ev(() => window.__play.aim(false));
      const hurtB = !!(await until(2, async () => (await B.ev(() => window.__play.hurt())) || dRec().mode === 3)) && (await B.ev(() => window.__play.hurt()));
      const strikes = async () => (await A.ev(() => window.__mp.ev.slice())).filter((e) => e.k === 'strike' && e.player === B.id);
      const shot = (await strikes())[0];
      await pvpDiag('shot', A, B, chassis, pw0);
      check('pvp: A shoots B and B takes it', !!shot && (hurtB || dRec().mode === 3), `from ${aim ? f2(aim[2]) : '?'} m at B's knee: A's page heard the strike ${shot ? `in B's ${shot.zone}` : 'not at all'}; B's page ${hurtB ? 'hurt' : dRec().mode === 3 ? 'dead' : 'not hurt'}${outB ? '' : ' (B was not on foot)'}`);
      // the sword: up close, lit looking away, swept across B's chest
      let near = null, cut = null;
      // (the cut is the first strike on B heard after the blade is out, whatever the shot did: the
      // second strike heard counted a missed shot's blade as no cut, mpflake)
      const swordFrom = Date.now();
      if (!deadYet()) {
        await walkTo(A, B.id, 3, 6);
        near = await closeTo(A, B.id, 0.8, 1.1);
        await A.ev(() => window.__play.slot(2));
        await waitServer(0.3);
        // (a swing across, and back if it missed: each a second of the server's, 160 degrees)
        let lit = 0;
        for (let sweep = 0; sweep < 3 && !cut && !deadYet(); sweep++) {
          if (sweep) near = await closeTo(A, B.id, 0.8, 1.1);
          const toward = await lookAtPart(A, B.id, 'chest');
          if (!toward) {
            // (mpflake diag: why A's page has no chest of B's to look at)
            const why = await A.ev((id) => { const P = window.__play; const parts = ['pelvis', 'chest', 'head', 'shin_l', 'shin_r'].map((n) => [n, P.partId(id, n), P.partId(id, n) != null ? P.hasObj(P.partId(id, n)) : null, P.part(id, n)]); const o = P.players().find((q) => q.id === id); return { parts, rec: o ? { mode: o.mode, feet: o.feet } : null, rt: P.renderT(), nt: P.serverT() }; }, B.id);
            note(`no chest: ${JSON.stringify(why)}`);
            await pvpDiag(`no chest ${sweep}`, A, B, chassis, pw0);
            break;
          }
          const from = sweep ? -1.4 : 1.4;
          await A.ev((y) => { window.__play.setYaw(y); window.__play.hold(true); }, toward[0] + from);
          await waitServer(0.6);
          lit = Math.max(lit, await A.ev(() => window.__play.blade()));
          await pvpDiag(`sword ${sweep}`, A, B, chassis, pw0);
          for (let k = 0; k <= 30; k++) { await A.ev(([y, p]) => window.__play.setView(y, p), [toward[0] + from - (2 * from * k) / 30, toward[1]]); await waitServer(1 / 30); }
          await A.ev(() => window.__play.hold(false));
          await waitServer(0.5);
          cut = (await strikes()).find((e) => e.w >= swordFrom) || null;
        }
        check('pvp: A cuts B with the sword', !!cut, cut ? `from ${f2(near)} m, struck in B's ${cut.zone}` : `from ${f2(near)} m, no second strike on B (the blade drawn out to ${f2(lit)})`);
      }
      // dead (the leg's wound kills in 10 s if the sword did not), then starting again
      const died = deadYet() || (await until(12, async () => deadYet()));
      if (died) { await waitServer(0.3); await A.shot('pvp-a-sees-b-dead.png', null); }
      const back = died ? await until(8, async () => dRec().mode === 0) : null;
      await waitServer(0.6);
      const { pages: [a, b, c], ref } = await ph.stop();
      // when each heard B dead, and drew him so; where he started again
      const firstDead = (recv) => { const r = recv.find((x) => x.ps.some((q) => q[0] === B.id && q[1] === 3)); return r || null; };
      const dDead = firstDead(ref);
      const heard = [a, b, c].map((p) => firstDead(p.recv));
      const drew = [a, c].map((p) => p.frames.find((f) => f.ps.some((q) => q[0] === B.id && q[1] === 3)) || null);
      check('death: A, B, C and D see B dead', !!dDead && heard.every((h) => h && h.t === dDead.t) && drew.every(Boolean),
        dDead ? `the server's snapshot of tick ${dDead.tick || Math.round(dDead.t * 60)} first had B dead; A, B and C heard it in that same snapshot ${heard.map((h, i) => `${['A', 'B', 'C'][i]} ${h ? ms(h.w - dDead.w) : 'never'}`).join(', ')} after D; A drew him dead ${drew[0] ? ms(drew[0].w - dDead.w) : 'never'} after, C ${drew[1] ? ms(drew[1].w - dDead.w) : 'never'}` : 'B never died');
      const reborn = dDead ? ref.find((r) => r.t > dDead.t && r.ps.some((q) => q[0] === B.id && q[1] === 0)) : null;
      const rb = reborn ? reborn.ps.find((q) => q[0] === B.id).slice(3, 6) : null;
      const drawnBack = rb ? [a, c].map((p) => p.frames.find((f) => f.w >= reborn.w && f.ps.some((q) => q[0] === B.id && q[1] === 0 && flat(q.slice(3, 6), rb) < 0.5)) || null) : [null, null];
      const lay = dDead ? dDead.ps.find((q) => q[0] === B.id) : null;
      check('death: B starts again, A and C see him there', !!back && !!rb && drawnBack.every(Boolean),
        rb ? `B on foot again ${f2(reborn.t - dDead.t)} s of the server's after he died, at (${f2(rb[0])}, ${f2(rb[2])}); A drew him there ${drawnBack[0] ? ms(drawnBack[0].w - reborn.w) : 'never'} after D heard it, C ${drawnBack[1] ? ms(drawnBack[1].w - reborn.w) : 'never'}${lay ? '' : ''}` : (died ? 'not back' : 'B never died'));
    }
    // ---- B leaves: A, C and D see him go
    {
      const ids = await A.ev((id) => ['pelvis', 'head', 'chest'].map((n) => window.__play.partId(id, n)), B.id);
      const left = Date.now();
      await B.close();
      B.closed = true;
      const gone = {};
      await until(6, async () => {
        for (const p of [A, C]) {
          if (gone[p.label]) continue;
          const g = await p.ev(([id, parts]) => { const P = window.__play, n = P.names(); return { named: id in n.names, drawn: P.players().some((q) => q.id === id), tag: n.tags.some((t) => t[0] === id), body: parts.filter((x) => x != null && P.hasObj(x)).length }; }, [B.id, ids]);
          if (!g.named && !g.drawn && !g.tag && g.body === 0) gone[p.label] = Date.now() - left;
        }
        const dn = D.names();
        if (gone.D === undefined && dn && !(B.id in dn.names) && !D.last().players.some((q) => q.id === B.id)) gone.D = Date.now() - left;
        return gone.A !== undefined && gone.C !== undefined && gone.D !== undefined;
      });
      for (const l of ['A', 'C']) check(`leave: ${l} sees B go`, gone[l] !== undefined, gone[l] !== undefined ? `B's name, tag, record and body gone ${ms(gone[l])} after B's page closed` : 'still there');
      const removed = D.messages.filter((m) => m.t === 'objs' && m.at >= left).flatMap((m) => m.remove || []);
      check('leave: D (a raw socket) is told B left', gone.D !== undefined && ids.every((x) => x === null || removed.includes(x)), `B out of the names and the snapshot ${gone.D !== undefined ? ms(gone.D) : 'never'} after; ${ids.filter((x) => x !== null && removed.includes(x)).length} of B's ${ids.filter((x) => x !== null).length} body parts looked at removed`);
    }
    // ---- A on the motorbike by the start, C looking on (from the dealership): A is drawn as their own body astride it,
    // never as the old boxes (D-192: "we should always see the real player")
    {
      // (the motorbike nearest the start, on C's page; in the bike's frame, x its left, y up, z its
      // nose: its saddle's hips and its grips, `astride.rs` and `arms::bars_of`)
      const bikeSlot = await A.ev((start) => {
        const P = window.__play;
        let best = null;
        P.vehicles().forEach((v, i) => {
          if (!v || v.model !== 'motorbike') return;
          const c = P.drawnPose(v.chassis);
          if (!c) return;
          const d = Math.hypot(c[0] - start[0], c[2] - start[2]);
          if (!best || d < best.d) best = { i, d };
        });
        return best ? best.i : null;
      }, D.welcome.city.start);
      const bikeAt = bikeSlot === null ? null : await A.ev((s) => { const P = window.__play, c = P.drawnPose(P.vehicles()[s].chassis); return c ? c.slice(0, 3) : null; }, bikeSlot);
      let on = null;
      if (bikeAt) {
        // (the bike's side with the most room: each way out from it square to its length or 45
        // degrees off that, the one whose point 5 m out is furthest from every other vehicle; A comes
        // to that point first, then in to 1.2 m from the bike. Straight at a spot beside it, A once
        // came from the south and stopped against the jeep parked 6 m in front of it, 6.45 m short)
        const way = await A.ev(([s, at]) => {
          const P = window.__play, vs = P.vehicles(), c = P.drawnPose(vs[s].chassis);
          const [x, y, z, w] = c.slice(3);
          const nose = [2 * (x * z + w * y), 2 * (y * z - w * x), 1 - 2 * (x * x + y * y)];
          const yaw = Math.atan2(nose[0], nose[2]);
          const others = [];
          vs.forEach((v, i) => { if (i === s || !v) return; const o = P.drawnPose(v.chassis); if (o && Math.hypot(o[0] - at[0], o[2] - at[2]) < 20) others.push(o); });
          let best = null;
          for (const a of [Math.PI / 2, Math.PI / 4, 3 * Math.PI / 4, -Math.PI / 2, -Math.PI / 4, -3 * Math.PI / 4]) {
            const d = [Math.sin(yaw + a), Math.cos(yaw + a)];
            const out = [at[0] + d[0] * 5, at[2] + d[1] * 5];
            const room = Math.min(99, ...others.map((o) => Math.hypot(o[0] - out[0], o[2] - out[1])));
            if (!best || room > best.room) best = { room, d, out };
          }
          return best;
        }, [bikeSlot, bikeAt]);
        const spot = [bikeAt[0] + way.d[0] * 1.2, bikeAt[1], bikeAt[2] + way.d[1] * 1.2];
        const out = [way.out[0], bikeAt[1], way.out[1]];
        let gap = Infinity;
        for (let tries = 0; tries < 2 && gap > 0.6; tries++) {
          await walkToPoint(A, out, 0.8, 30);
          await walkToPoint(A, spot, 0.6, 10);
          gap = await stepTo(A, spot, 0.4);
        }
        note(`bike: A ${f2(gap)} m from the spot beside the motorbike (the side with ${f2(way.room)} m to the nearest other vehicle 5 m out), mode ${await A.mode()}`);
        const w0 = Date.now(), t0 = serverNow();
        A.useSeen = [];
        while (on === null && serverNow() - t0 < 6 && Date.now() - w0 < 90000) {
          await A.ev((s) => { const P = window.__play, c = P.drawnPose(P.vehicles()[s].chassis); if (c) P.lookAt([c[0], c[1] + 0.3, c[2]]); }, bikeSlot);
          await waitServer(0.15);
          const u = await A.ev(() => window.__play.eUse());
          A.useSeen.push(JSON.stringify(u));
          if (u && u.k === 'handle' && u.veh === bikeSlot) {
            await A.ev(() => window.__play.press('KeyE'));
            if (await until(2.5, async () => (await A.mode()) === 1)) on = Date.now() - w0;
          }
        }
      }
      check('bike: A gets on the motorbike by the start', on !== null, on !== null ? `on in ${ms(on)}` : `not on (bike ${bikeSlot} at ${JSON.stringify(bikeAt)}; E offered ${offered(A)})`);
      if (on !== null) {
        // (C watches A swing a leg over it, D-193: A's pelvis and right shin as C draws them, in the
        // bike's frame, every 40 ms of the server's until the move is over)
        const path = [];
        const t1 = serverNow();
        while (serverNow() - t1 < 2.5) {
          const s = await C.ev(([s, who]) => {
            const P = window.__play, v = P.vehicles()[s], c = v && P.drawnPose(v.chassis);
            const q = P.players().find((x) => x.id === who);
            if (!c) return null;
            const [x, y, z, w] = c.slice(3);
            const local = (p) => {
              const d = [p[0] - c[0], p[1] - c[1], p[2] - c[2]], q = [-x, -y, -z, w];
              const ix = q[3] * d[0] + q[1] * d[2] - q[2] * d[1], iy = q[3] * d[1] + q[2] * d[0] - q[0] * d[2], iz = q[3] * d[2] + q[0] * d[1] - q[1] * d[0], iw = -q[0] * d[0] - q[1] * d[1] - q[2] * d[2];
              return [ix * q[3] + iw * -q[0] + iy * -q[2] - iz * -q[1], iy * q[3] + iw * -q[1] + iz * -q[0] - ix * -q[2], iz * q[3] + iw * -q[2] + ix * -q[1] - iy * -q[0]];
            };
            const pel = P.part(who, 'pelvis'), shin = P.part(who, 'shin_r'), shinL = P.part(who, 'shin_l');
            return { act: q ? q.act & 15 : null, pel: pel && local(pel), shin: shin && local(shin), shinL: shinL && local(shinL) };
          }, [bikeSlot, A.id]);
          if (s && s.pel) path.push(s);
          if (s && s.act !== 12 && path.some((p) => p.act === 12)) break;
          await waitServer(0.04);
        }
        let jump = 0;
        for (let i = 1; i < path.length; i++) jump = Math.max(jump, Math.hypot(...path[i].pel.map((u, j) => u - path[i - 1].pel[j])));
        const moving = path.filter((p) => p.act === 12);
        const side = moving.length ? Math.max(...moving.map((p) => Math.abs(p.pel[0]))) : 0;
        const legUp = moving.length ? Math.max(...moving.map((p) => Math.max(p.shin ? p.shin[1] : 0, p.shinL ? p.shinL[1] : 0))) : 0;
        check('bike: C sees A swing a leg over the motorbike, no jump', moving.length >= 5 && side > 0.25 && legUp > 0.2 && jump < 0.3,
          `${moving.length} of ${path.length} samples during the move; A's pelvis out to ${f2(side)} m beside the saddle, a shin up to ${f2(legUp)} m in the bike's frame, the largest step between samples ${f2(jump)} m`);
        await waitServer(0.5);
        // what C draws of A and of the bike, in the bike's frame
        const seen = await C.ev(([s, who]) => {
          const P = window.__play, v = P.vehicles()[s], c = v && P.drawnPose(v.chassis);
          if (!c) return null;
          const [x, y, z, w] = c.slice(3);
          const local = (p) => {
            const d = [p[0] - c[0], p[1] - c[1], p[2] - c[2]], q = [-x, -y, -z, w];
            const ix = q[3] * d[0] + q[1] * d[2] - q[2] * d[1], iy = q[3] * d[1] + q[2] * d[0] - q[0] * d[2], iz = q[3] * d[2] + q[0] * d[1] - q[1] * d[0], iw = -q[0] * d[0] - q[1] * d[1] - q[2] * d[2];
            return [ix * q[3] + iw * -q[0] + iy * -q[2] - iz * -q[1], iy * q[3] + iw * -q[1] + iz * -q[0] - ix * -q[2], iz * q[3] + iw * -q[2] + ix * -q[1] - iy * -q[0]];
          };
          const parts = {};
          for (const n of ['pelvis', 'head', 'forearm_l', 'forearm_r', 'shin_l', 'shin_r']) { const p = P.part(who, n); parts[n] = p ? local(p).map((u) => +u.toFixed(2)) : null; }
          // (the bike's objects over its saddle, where the old rider's torso and head boxes were: each
          // drawn with nothing now)
          const over = [];
          for (const id of v.body || []) {
            const p = P.drawnPose(id);
            if (!p) continue;
            const l = local(p);
            if (l[1] > 0.45 && Math.abs(l[2]) < 0.4 && Math.abs(l[0]) < 0.3) over.push({ id, at: l.map((u) => +u.toFixed(2)), colours: (P.objColours(id) || []).length });
          }
          return { parts, over, me: (P.players().find((q) => q.id === who) || {}).mode };
        }, [bikeSlot, A.id]);
        const pts = seen ? seen.parts : {};
        const near = (p, q, r) => !!p && Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]) < r;
        const body = !!seen && seen.me === 1 && near(pts.pelvis, [0, 0.4, -0.18], 0.3) && !!pts.head && pts.head[1] > pts.pelvis[1] + 0.35
          && near(pts.forearm_l, [0.3, 0.42, 0.55], 0.45) && near(pts.forearm_r, [-0.3, 0.42, 0.55], 0.45) && !!pts.shin_l && !!pts.shin_r;
        const boxes = !!seen && seen.over.length >= 2 && seen.over.every((o) => o.colours === 0);
        check('bike: C draws A astride the motorbike as their body, not a box', body && boxes,
          seen ? `A's parts in the bike's frame (x left, y up, z nose): ${JSON.stringify(pts)}; the bike's objects over its saddle ${JSON.stringify(seen.over)} (colours drawn)` : 'the bike not drawn');
        const cAt = await C.ev((who) => window.__play.part(who, 'pelvis'), A.id);
        if (cAt) await C.shot('bike-c-sees-a-ride.png', [cAt[0] + 2.2, cAt[1] + 0.6, cAt[2] + 2.2, cAt[0], cAt[1] + 0.1, cAt[2]]);
        await A.ev(() => window.__play.quit());
        // (off along a path, D-193)
        await until(3, async () => (await A.mode()) === 0);
        await waitServer(0.3);
      }
    }
    // ---- the horde, last (the players' checks are done): zombies climb out across the town, and
    // A, C and D get and draw their bodies alike, under the load of a crowd of ragdolls. The rest of
    // the check runs with none (`CALM`); here the server is told, by its settings file read again,
    // to keep 12 and raise one a second. They come out of the town's sources, the nearest 25 m and
    // more from A and C, and hunt; 4 s of the server's are sampled once six are up.
    {
      // (D's objects of zombies' parts: a mesh part named, of no player and no robot)
      const zombieParts = () => {
        const ids = new Set();
        const isZombie = (o) => (o.parts || []).some((q) => q.k === 'mesh' && q.c && q.c.part && q.c.who === undefined && q.c.robot === undefined && !q.c.human);
        for (const o of D.welcome.objs || []) if (isZombie(o)) ids.add(o.id);
        for (const m of D.messages) if (m.t === 'objs') { for (const o of m.add || []) if (isZombie(o)) ids.add(o.id); for (const r of m.remove || []) ids.delete(r); }
        return [...ids];
      };
      const calm = zombieParts().length;
      writeSettings(Object.assign({}, CALM, { horde: 12, rise_every: 1 }));
      const t0 = serverNow();
      const up = await until(30, async () => zombieParts().length >= 6 * 14);
      const ids = zombieParts();
      note(`the horde: ${calm} zombie parts before; ${ids.length} (${Math.floor(ids.length / 14)} zombies) after ${f2(serverNow() - t0)} s of the server's`);
      if (up) {
        // (every zombie drawn with its body: the world had none when the pages joined, and a mesh
        // made after that was taken as told and never sent, so a zombie made then was drawn empty,
        // zdraw; and every body on the pages, the robots' and the players' as well, the same)
        const bare = await Promise.all([A, C].map((p) => p.ev((ids) => ({ z: window.__play.meshless(ids), all: window.__play.meshless(null) }), ids)));
        check('horde: A and C draw every zombie with its body, and every other body too', bare.every((b) => b.z === 0 && b.all === 0), `${ids.length} zombie parts; drawn empty on A ${bare[0].z} (of every body ${bare[0].all}), on C ${bare[1].z} (${bare[1].all})`);
        const ph = await phase([A, C], ids, []);
        await waitServer(4);
        const { pages: [a, c], ref, speed } = await ph.stop();
        writeSettings(CALM);
        note(`the horde: the server at ${Math.round(speed * 100)}% of real time`);
        let tickDiff = 0, common = 0, moved = 0;
        const err = [[], []], deg = [[], []], lag = [[], []];
        for (let k = 0; k < ids.length; k++) {
          const r = carTracking([a, c], ref, k);
          tickDiff = Math.max(tickDiff, r.tickDiff); common += r.common; moved = Math.max(moved, r.moved);
          r.out.forEach((o, i) => { err[i].push(o.errRt.p95); deg[i].push(o.degRt.p95); lag[i].push(o.lag.med); });
        }
        const worst = (xs) => Math.max(...xs.filter(Number.isFinite));
        check('horde: A and C get every zombie part\'s pose as D does at each tick', common > 20 * ids.length && tickDiff === 0, `${ids.length} parts of ${Math.floor(ids.length / 14)} zombies, ${common} poses matched, largest difference ${tickDiff}`);
        check('horde: A and C draw the zombies where the server had them', moved > 1 && [0, 1].every((i) => worst(err[i]) < 0.02 && worst(deg[i]) < 0.5),
          `the most a part went ${f2(moved)} m; ${['A', 'C'].map((l, i) => `${l} at most ${f3(worst(err[i]))} m and ${f2(worst(deg[i]))} deg (a part's p95) from its pose at the time shown`).join(', ')}`);
        const lagA = stats(a.frames.length ? lag[0] : []), lagC = stats(lag[1]);
        timed('horde: A and C draw the zombies soon after', speed, lagA.max < 200 && lagC.max < 200, `the median lag of a part at most A ${ms(lagA.max)}, C ${ms(lagC.max)} after D heard it`);
      } else {
        writeSettings(CALM);
        check('horde: zombies climb out', false, `${ids.length} zombie parts after 30 s of the server's`);
      }
    }
    const errs = everyone.flatMap((p) => p.errors.map((e) => `${p.label}: ${e}`));
    check('pages: no page errors', !errs.length, errs.length ? errs.slice(0, 5).join(' | ') : 'none on any page');
  } catch (e) {
    check('run', false, e.stack || String(e));
  } finally {
    if (D) D.close();
    if (browser) await browser.close().catch(() => null);
    // (the server's own lines kept beside the pictures: deaths and their causes among them)
    try { if (server) fs.writeFileSync(path.join(OUT, 'server.log'), server.log()); } catch (_) { /* only for looking into */ }
    await stopServer();
  }
  const n = (w) => results.filter((r) => r.word === w).length;
  const bad = n('FAIL');
  console.log(`mp: ${n('PASS')} passed, ${bad} failed, ${n('WAIVED')} waived in ${secs()} s`);
  process.exit(bad ? 1 : 0);
})();
