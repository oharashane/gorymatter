// How loud the game page plays each sound (D-179), for the zombies' ears: every sound the page
// makes for an event (its `SOUNDS`, keyed by the event's kind, with the variants whose loudness
// depends on what the event says), the footsteps and the thud of a fall, and the loops the page
// plays for what goes on (another car's engine, a tyre's skid, a police siren, the sword lit, the
// gravity wand's beam held, a fire's crackle, a robot's bubble's hum). Each is made offline as the page makes it (`__envelope`'s way: the
// page's own functions into an OfflineAudioContext, no compressor), `RUNS` times (its noise is
// random), and its loudness is the mean of each run's loudest 5 ms (RMS). With it go the page's own
// fall-off for it (a panner: inverse, its ref distance and rolloff).
//
//     node train/runs/ears/loud.js [out.rs]
//
// loads crates/play/web/index.html from the disk (no server: nothing joins), prints a table and
// writes crates/play/src/loud.rs (or `out.rs`), the server's table. Run it again when a page sound
// changes; play's `every_page_sound_has_a_loudness` says when one has none.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');

const ROOT = path.resolve(__dirname, '../../..');
const PAGE = path.join(ROOT, 'crates/play/web/index.html');
const OUT = process.argv[2] || path.join(ROOT, 'crates/play/src/loud.rs');
const RUNS = 20;
// the page's panner for an event's sound (`panAt`)
const PAN = [4, 1.2];

// [key, the SOUNDS name, its event's fields, seconds]: the variants
const VARIANTS = [
  ['shot:pistol', 'shot', { kind: 'pistol' }],
  ['shot:rifle', 'shot', { kind: 'rifle' }],
  ['shot:shotgun', 'shot', { kind: 'shotgun' }],
  // a crash by its change of speed (the page: k = dv / 8, at most 1)
  ['crash:0', 'crash', { dv: 0.001 }], ['crash:0.5', 'crash', { dv: 4 }], ['crash:1', 'crash', { dv: 8 }],
  // a thing hitting something, by what it is and how hard (k = (p - 30) / 300, 0.12 to 1)
  // (a loose wheel's tyre bouncing, D-200)
  ...['wood', 'flesh', 'glass', 'metal', 'tyre'].flatMap((m) => [[`hit:${m}:0`, 'hit', { m, p: 60 }], [`hit:${m}:1`, 'hit', { m, p: 330 }]]),
  // a vehicle landing (k = dv / 7), metal bending (k = m / 0.4), a fist on glass (k = n / of)
  ['land:0', 'land', { dv: 0.001 }], ['land:1', 'land', { dv: 7 }],
  ['crunch:0', 'crunch', { m: 0.001 }], ['crunch:1', 'crunch', { m: 0.4 }],
  ['pane:0', 'pane', { n: 1, of: 1e9 }], ['pane:1', 'pane', { n: 5, of: 5 }],
  ['punch:flesh', 'punch', { what: 'zombie' }], ['punch:car', 'punch', { what: 'car' }],
  ['punch:solid', 'punch', { what: 'wall' }], ['punch:air', 'punch', { what: 'air' }],
  ['puncture:burst', 'puncture', { cause: 'round' }], ['puncture:hiss', 'puncture', { cause: 'glass' }],
  ['engine:crank', 'engine', { why: 'crank', secs: 0.6 }], ['engine:start', 'engine', { why: 'start' }],
  ['engine:stall', 'engine', { why: 'stall' }], ['engine:off', 'engine', { why: 'off' }],
  ['throw:beam', 'throw', { beam: true }], ['throw:hard', 'throw', { hard: true }], ['throw:soft', 'throw', {}],
  ['tear:glass', 'tear', { panel: 'windscreen' }], ['tear:metal', 'tear', { panel: 'door_l' }],
  ['cut:head', 'cut', { part: 'head' }], ['cut:limb', 'cut', { part: 'arm' }],
  // cut through along the blade's plane: its slice, with a crack through bone (the abdomen none)
  ['cut:head:through', 'cut', { part: 'head', through: [0, 1, 0], bone: true }],
  ['cut:limb:through', 'cut', { part: 'forearm_l', through: [0, 1, 0], bone: true }],
  ['cut:flesh:through', 'cut', { part: 'abdomen', through: [0, 1, 0], bone: false }],
  ['gave:lit', 'gave', { lights: [1], mat: 'steel' }], ['gave:wood', 'gave', { mat: 'wood' }], ['gave:steel', 'gave', { mat: 'steel' }],
  ['strike:flesh', 'strike', { flesh: true }], ['strike:solid', 'strike', {}],
  ['swish:0', 'swish', { v: 0.001 }], ['swish:1', 'swish', { v: 15 }],
  ['dump:1', 'dump', { n: 1 }], ['dump:4', 'dump', { n: 4 }],
  ['ring', 'ring', { at: [0, 40, 120], size: 1 }],
  ['robot_blink', 'robot_blink', { out: true }],
  ['erase_blast', 'erase_blast', {}],
  // bats bursting out, by how many (D-181: the page's k from one to ten)
  ['bats:1', 'bats', { n: 1 }], ['bats:10', 'bats', { n: 10 }],
  // an engine overheating, by how near failing (D-188's fourth addition: the strain from 0.7, the
  // steam's hiss with it at 1)
  ['engine_hot:0', 'engine_hot', { h: 0.7 }], ['engine_hot:1', 'engine_hot', { h: 1 }],
  // prying your way out of a wreck (D-196): a tap's dent, the roof's seam torn, its groan as it folds
  // (its rate from 0.1 to 0.6 rad/s: at its hardest), a jammed latch's pop, a door's hinges giving
  ['pry:dent', 'pry', { what: 'dent' }], ['pry:seam', 'pry', { what: 'seam' }], ['pry:groan', 'pry', { what: 'groan', rate: 0.6 }],
  ['pry:latch', 'pry', { what: 'latch' }], ['pry:hinge', 'pry', { what: 'hinge' }],
  // a bare hub grinding along (D-200: by its car's speed, 0 to 15 m/s), a wheel being fitted (the
  // wrench each second, the clunk as it goes on)
  ['hub_scrape:0', 'hub_scrape', { s: 0.001 }], ['hub_scrape:1', 'hub_scrape', { s: 15 }],
  ['wheel_fit:0', 'wheel_fit', { done: false }], ['wheel_fit:1', 'wheel_fit', { done: true }],
  // footsteps as another's (`g` 0.8) at a run's loudness (k 1: the page's `stepLoud` scales them,
  // all of their parts alike), on the asphalt and on the sidewalk; the thud of a fall
  ['step:soft', 'step', { k: 1, g: 0.8, hard: false }], ['step:hard', 'step', { k: 1, g: 0.8, hard: true }],
  ['thud:0', 'thud', { k: 0.39 }], ['thud:1', 'thud', { k: 1 }],
  // a flown round's end by what it met (D-198; flesh and glass are heard by their own events)
  ...['steel', 'metal', 'concrete', 'asphalt', 'wood', 'earth', 'soft'].map((m) => [`impact:${m}`, 'impact', { m }]),
];
// SOUNDS' names whose only key is a variant above
const BY_VARIANT = new Set(VARIANTS.map((v) => v[1]));

(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage();
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto('file://' + PAGE);
  await page.waitForFunction(() => window.__envelope, null, { timeout: 60000 });
  const names = await page.evaluate(() => Object.keys(window.__audioBits.SOUNDS));
  const cases = [];
  for (const n of names) if (!BY_VARIANT.has(n)) cases.push([n, n, {}]);
  cases.push(...VARIANTS);
  const rows = [];
  for (const [key, name, arg] of cases) {
    const tops = [];
    for (let r = 0; r < RUNS; r++) {
      try {
        const e = await page.evaluate(([n, a]) => window.__envelope(n, 3.5, a), [name, arg]);
        tops.push(e.top);
      } catch (err) { tops.push(NaN); }
    }
    const top = tops.reduce((a, b) => a + b, 0) / tops.length;
    rows.push([key, top, PAN[0], PAN[1]]);
  }
  // the loops, made offline as the page makes them (`startLoops` and what sets each a frame)
  const loops = await page.evaluate(async (runs) => {
    const { ENGINES, lopeAt, IDLE_RPM } = window.__audioBits;
    const SR = 48000;
    const render = async (secs, build) => {
      const off = new OfflineAudioContext(1, Math.ceil(SR * secs), SR);
      const nb = off.createBuffer(1, SR * 2, SR), d = nb.getChannelData(0);
      for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
      build(off, nb, off.destination);
      const x = (await off.startRendering()).getChannelData(0), win = SR * 0.005;
      let top = 0;
      // (from 0.3 s: the loops' gains are set, not ramped, but the filters settle)
      for (let i = Math.floor(SR * 0.3); i + win <= x.length; i += win) { let a = 0; for (let j = i; j < i + win; j++) a += x[j] * x[j]; top = Math.max(top, Math.sqrt(a / win)); }
      return top;
    };
    const osc = (ac, type, f) => { const o = ac.createOscillator(); o.type = type; o.frequency.value = f; o.start(); return o; };
    const gain = (ac, v) => { const g = ac.createGain(); g.gain.value = v; return g; };
    const loopNoise = (ac, nb) => { const n = ac.createBufferSource(); n.buffer = nb; n.loop = true; n.start(0, Math.random()); return n; };
    // another car's engine (`updateOtherEngine`), a model at rpm
    const engine = (model, rpm) => (ac, nb, out) => {
      const E = ENGINES[model];
      const f = ac.createBiquadFilter(); f.type = 'lowpass';
      const lope = gain(ac, 1), g = gain(ac, 0);
      f.connect(lope); lope.connect(g); g.connect(out);
      if (E.ev) {
        const f0 = 30 + rpm / E.div, k = Math.min(1, rpm / 1500);
        osc(ac, 'sawtooth', f0).connect(f); osc(ac, 'square', f0 * E.second).connect(f);
        f.frequency.value = E.cut + rpm * E.perRpm; g.gain.value = E.gain * 0.05 * k;
        return;
      }
      const r = Math.max(rpm, 600), base = r / E.div;
      osc(ac, 'sawtooth', base).connect(f); osc(ac, 'square', base * E.second).connect(f);
      f.frequency.value = E.cut + r * E.perRpm;
      g.gain.value = E.gain * (0.05 + Math.min(r, 7000) / 7000 * 0.07);
      const lo = osc(ac, 'sine', base / E.lopeDiv), lod = gain(ac, lopeAt(E, model, r)); lo.connect(lod); lod.connect(lope.gain);
      const clat = E.clatter || 0;
      if (clat) {
        const cf = ac.createBiquadFilter(); cf.type = 'bandpass'; cf.frequency.value = 2200; cf.Q.value = 1.5;
        const cg = gain(ac, clat); loopNoise(ac, nb).connect(cf); cf.connect(cg); cg.connect(lope);
        const co = osc(ac, 'square', base), cd = gain(ac, clat); co.connect(cd); cd.connect(cg.gain);
      }
    };
    // a tyre's skid at `s` (`skidAt`)
    const skid = (s) => (ac, nb, out) => {
      const o = osc(ac, 'sawtooth', 620 + 320 * s + 20), vib = osc(ac, 'sine', 10), vd = gain(ac, 25); vib.connect(vd); vd.connect(o.frequency);
      const of = ac.createBiquadFilter(); of.type = 'bandpass'; of.frequency.value = 1100; of.Q.value = 4;
      const nf = ac.createBiquadFilter(); nf.type = 'bandpass'; nf.frequency.value = 2400; nf.Q.value = 3;
      const g = gain(ac, 0.22 * s + 0.04); o.connect(of); of.connect(g); loopNoise(ac, nb).connect(nf); nf.connect(g); g.connect(out);
    };
    // a police car's siren on (`startLoops`, set to 0.09 while one sounds)
    const siren = (ac, nb, out) => {
      const o1 = osc(ac, 'square', 700), o2 = osc(ac, 'square', 1050), l = osc(ac, 'triangle', 0.25);
      const d1 = gain(ac, 380), d2 = gain(ac, 570); l.connect(d1); d1.connect(o1.frequency); l.connect(d2); d2.connect(o2.frequency);
      const f = ac.createBiquadFilter(); f.type = 'bandpass'; f.frequency.value = 1300; f.Q.value = 1.2;
      const g = gain(ac, 0.09); o1.connect(f); o2.connect(f); f.connect(g); g.connect(out);
    };
    // the sword lit (its blade's two tones at full length, still and swung at 15 m/s), the gravity
    // wand's beam held (`startLoops`' blade, blade2 and beam, as each frame sets them)
    const blade = (speed) => (ac, nb, out) => {
      const o = osc(ac, 'triangle', 220 + Math.min(speed, 20) * 9), g = gain(ac, 0.03 * (1 + Math.min(speed, 15) / 7));
      const o2 = osc(ac, 'sine', 660 + Math.min(speed, 20) * 20), g2 = gain(ac, 0.008 * 1.5);
      o.connect(g); g.connect(out); o2.connect(g2); g2.connect(out);
    };
    const beam = (ac, nb, out) => { const o = osc(ac, 'sine', 330), g = gain(ac, 0.05); o.connect(g); g.connect(out); };
    // a lowrider's four pumps flat out (`updatePumpSound`), the roadster's four nozzles firing
    // (`updateThrustSound`), its fans (`updateFanSound`)
    const pumps = (ac, nb, out) => {
      const f = ac.createBiquadFilter(); f.type = 'bandpass'; f.frequency.value = 1900; f.Q.value = 0.8;
      const g = gain(ac, 0.035 * 2), o2g = gain(ac, 0.35);
      osc(ac, 'sawtooth', 440).connect(f); const o2 = osc(ac, 'square', 220); o2.connect(o2g); o2g.connect(f); f.connect(g); g.connect(out);
    };
    const thrust = (ac, nb, out) => {
      const n = loopNoise(ac, nb), f = ac.createBiquadFilter(); f.type = 'bandpass'; f.frequency.value = 2200; f.Q.value = 0.5;
      const lo = ac.createBiquadFilter(); lo.type = 'lowpass'; lo.frequency.value = 260; const loG = gain(ac, 0.8), g = gain(ac, 0.09 * 2);
      n.connect(f); n.connect(lo); lo.connect(loG); loG.connect(g); f.connect(g); g.connect(out);
    };
    const fans = (ac, nb, out) => {
      const n = loopNoise(ac, nb), f = ac.createBiquadFilter(); f.type = 'bandpass'; f.frequency.value = 900; f.Q.value = 1.4;
      const o = osc(ac, 'sawtooth', 420), of = ac.createBiquadFilter(); of.type = 'lowpass'; of.frequency.value = 1200;
      const og = gain(ac, 0.12), g = gain(ac, 0.05); n.connect(f); f.connect(g); o.connect(of); of.connect(og); og.connect(g); g.connect(out);
    };
    // a fire's crackle (`updateFires`, D-188): two seconds of low roar with pops, at 0.22
    const fire = (ac, nb, out) => {
      const n = ac.sampleRate * 2, b = ac.createBuffer(1, n, ac.sampleRate), d = b.getChannelData(0); let lp = 0;
      for (let i = 0; i < n; i++) { lp += (Math.random() * 2 - 1 - lp) * 0.04; d[i] = lp * 2.2; }
      for (let k = 0; k < 70; k++) {
        const at = Math.floor(Math.random() * (n - 2000)), amp = 0.2 + Math.random() * 0.8, len = 80 + Math.random() * 900;
        for (let i = 0; i < len; i++) d[at + i] += (Math.random() * 2 - 1) * amp * Math.exp(-i / (len / 4));
      }
      const src = ac.createBufferSource(); src.buffer = b; src.loop = true; src.start(0, Math.random() * 2);
      const g = gain(ac, 0.22); src.connect(g); g.connect(out);
    };
    // a robot's bubble's hum (`startLoops`' bubble, D-194), at 0.05
    const bubble = (ac, nb, out) => {
      const f = ac.createBiquadFilter(); f.type = 'bandpass'; f.frequency.value = 300; f.Q.value = 0.9;
      const g = gain(ac, 0.05);
      const o2 = osc(ac, 'sawtooth', 181), w = osc(ac, 'sine', 6), wd = gain(ac, 9); w.connect(wd); wd.connect(o2.frequency);
      osc(ac, 'square', 120).connect(f); o2.connect(f);
      const nf = ac.createBiquadFilter(); nf.type = 'highpass'; nf.frequency.value = 4200; const ng = gain(ac, 0.35);
      loopNoise(ac, nb).connect(nf); nf.connect(ng); ng.connect(g); f.connect(g); g.connect(out);
    };
    // the robots' attack helicopter's rotor at its speed (`updateHeliSound`, D-205: the helicopter's
    // loop `HELIS.gunship.loud` times as loud, its tail rotor at its gearing): the blades' slap twice
    // a turn, the air through the disc, the tail rotor's whine
    const rotor = (lo, tail) => (ac, nb, out) => {
      const w = 400 * Math.PI / 30, n = loopNoise(ac, nb);
      const sf = ac.createBiquadFilter(); sf.type = 'bandpass'; sf.frequency.value = 320; sf.Q.value = 0.8;
      const slap = gain(ac, 0.11 * lo), lfo = osc(ac, 'sawtooth', w / Math.PI), depth = gain(ac, -0.1 * lo);
      lfo.connect(depth); depth.connect(slap.gain);
      const wf = ac.createBiquadFilter(); wf.type = 'lowpass'; wf.frequency.value = 700; const wash = gain(ac, 0.05 * lo);
      n.connect(sf); sf.connect(slap); slap.connect(out); n.connect(wf); wf.connect(wash); wash.connect(out);
      const tg = gain(ac, 0.02 * lo); osc(ac, 'triangle', w * tail / Math.PI).connect(tg); tg.connect(out);
    };
    const list = [
      ['rotor:gunship', rotor(4, 3.7), 4, 1.1],
      ['bubble', bubble, 4, 1.2],
      ['fire', fire, 3, 1.4],
      ['engine:idle', engine('sedan', IDLE_RPM.sedan || 800), 4, 1.3],
      ['engine:red', engine('sedan', ENGINES.sedan.red), 4, 1.3],
      ['engine:ev', engine('cyber', 3000), 4, 1.3],
      ['skid:0', skid(0), 5, 1.2], ['skid:1', skid(1), 5, 1.2],
      ['siren', siren, 8, 1.0],
      ['blade:0', blade(0), 4, 1.2], ['blade:1', blade(15), 4, 1.2],
      ['beam', beam, 4, 1.2],
      ['pumps', pumps, 4, 1.2], ['thrust', thrust, 5, 1.0], ['fans', fans, 4, 1.2],
    ];
    const out = [];
    for (const [key, build, ref, roll] of list) {
      let sum = 0;
      for (let r = 0; r < runs; r++) sum += await render(1.5, build);
      out.push([key, sum / runs, ref, roll]);
    }
    return out;
  }, RUNS);
  rows.push(...loops);
  await browser.close();
  if (errs.length) console.log('page errors:', JSON.stringify(errs.slice(0, 5)));
  rows.sort((a, b) => (a[0] < b[0] ? -1 : 1));
  // the reach each would have with the pistol at 120 m (`hear::reach_of_level`), for the table
  const pistol = rows.find((r) => r[0] === 'shot:pistol')[1];
  const thr = pistol * PAN[0] / (PAN[0] + PAN[1] * (120 - PAN[0]));
  const reach = (top, ref, roll) => (top > thr ? ref + ref * (top / thr - 1) / roll : 0);
  for (const [key, top, ref, roll] of rows) console.log(`${key.padEnd(18)} ${Number.isFinite(top) ? top.toFixed(4) : '  none'}  ref ${ref} roll ${roll}  ~${Number.isFinite(top) ? reach(top, ref, roll).toFixed(1) : '-'} m`);
  const day = new Date().toISOString().slice(0, 10);
  const lines = rows.filter((r) => Number.isFinite(r[1])).map(([k, top, ref, roll]) => `    ("${k}", ${top.toFixed(4)}, ${ref.toFixed(1)}, ${roll.toFixed(1)}),`);
  const failed = rows.filter((r) => !Number.isFinite(r[1])).map((r) => r[0]);
  fs.writeFileSync(OUT, `//! How loud the game page plays each sound (D-179), made by \`node train/runs/ears/loud.js\` from
//! \`crates/play/web/index.html\` on ${day}: each the mean of ${RUNS} renders' loudest 5 ms (RMS), as the
//! page makes it offline, with the page's own fall-off for it (an inverse panner's ref distance, m,
//! and rolloff). A key is an event's kind (the page's \`SOUNDS\` entry of that name), \`kind:variant\`
//! where its loudness depends on what the event says, or a loop the page plays. Made again when a
//! page sound changes; play's \`every_page_sound_has_a_loudness\` says when one has none.${failed.length ? `\n//! Not made offline: ${failed.join(', ')}.` : ''}

/// (key, loudness, ref m, rolloff)
pub(crate) const LOUD: &[(&str, f32, f32, f32)] = &[
${lines.join('\n')}
];
`);
  console.log(`wrote ${OUT}: ${lines.length} sounds${failed.length ? `; not made: ${failed.join(', ')}` : ''}`);
})();
