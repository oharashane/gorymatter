// D-188's page measure: joins a server running fire's alley demo as 'pagecost' (its gm-name),
// and reads the page's draw calls and triangles, its fire's own time a frame and its flames as the
// spell is cast and while the stack burns (looking at it).
//   node train/runs/fire/pagecost.js PORT SERVERLOG
const fs = require('fs');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, log] = process.argv;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
(async () => {
  const b = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const p = await b.newPage({ viewport: { width: 1280, height: 720 } });
  await p.addInitScript(() => { try { localStorage.setItem('gm-name', 'pagecost'); } catch (e) {} document.cookie = 'gm-name=pagecost; path=/; max-age=86400; SameSite=Lax'; });
  const errs = [];
  p.on('pageerror', (e) => errs.push(e.message));
  await p.goto(`http://127.0.0.1:${port}/`);
  await p.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await p.evaluate(() => { document.getElementById('lock').hidden = true; });
  let first = null;
  for (let i = 0; i < 3000 && !first; i++) { first = fs.readFileSync(log, 'utf8').match(/fire demo: alley: stack at \(([-\d.]+), ([-\d.]+), ([-\d.]+)\) along \(([-\d.]+), ([-\d.]+)\)/); if (!first) await sleep(100); }
  const base = [Number(first[1]), Number(first[2]), Number(first[3])], a = [Number(first[4]), 0, Number(first[5])];
  const eye = [base[0] - a[0] * 11, base[1] + 3, base[2] - a[2] * 11];
  await p.evaluate((c) => window.__play.cam(c), [eye[0], eye[1], eye[2], base[0], base[1] + 1.5, base[2]]);
  const read = async (label) => {
    await p.evaluate(() => window.__play.fireCost());
    const calls = [], tris = [];
    const t0 = Date.now();
    let frames0 = await p.evaluate(() => window.__play.snaps());
    for (let i = 0; i < 20; i++) { const r = await p.evaluate(() => window.__play.render()); calls.push(r.calls); tris.push(r.triangles); await sleep(150); }
    const fc = await p.evaluate(() => window.__play.fireCost());
    const f = await p.evaluate(() => window.__play.fires());
    const mean = (x) => x.reduce((s, v) => s + v, 0) / x.length;
    console.log(`PAGE ${label}: draw calls ${mean(calls).toFixed(1)} (most ${Math.max(...calls)}), triangles ${Math.round(mean(tris))}, the fire's own time ${fc.ms.toFixed(3)} ms a frame over ${fc.frames} frames, flames ${f.flames} drawn as ${f.drawn} instances, char ${f.chars} objects, fire lights lit ${f.lit}, particles ${await p.evaluate(() => window.__play.particles())}`);
  };
  await read('as the spell is cast');
  // the stack at its height (the server's log says how hot)
  for (let i = 0; i < 6000; i++) {
    const all = [...fs.readFileSync(log, 'utf8').matchAll(/fire demo: ([\d.]+) s: at .* burning (\d+) heat (\d+) kW/g)];
    const m = all[all.length - 1];
    if (m && Number(m[3]) > Number(process.env.HEAT || 3000)) { console.log(`server: ${m[0]}`); break; }
    await sleep(500);
  }
  await read('the stack burning');
  console.log('errors', JSON.stringify(errs));
  await b.close();
})().catch((e) => { console.error(e); process.exit(1); });
