// D-188's fourth addition: the engine's temperature dial on the dash, from the driver's seat. With a
// server of fire's demo on PORT (`PLAY_FIRE_DEMO=petrol`, the sedan in neutral, W held), the page
// joins as 'film', waits for the scene, looks down at the cluster from the seat and takes a still a
// second (OUTDIR/dash-NNs.png) with the engine's heat the server's log last gave in times.txt, for
// SECS seconds.
//   node train/runs/fire/dash.js PORT OUTDIR SERVERLOG
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , port, out, log] = process.argv;
const SECS = Number(process.env.SECS || 45), PITCH = Number(process.env.PITCH || -0.32);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(() => { try { localStorage.setItem('gm-name', 'film'); } catch (e) {} document.cookie = 'gm-name=film; path=/; max-age=86400; SameSite=Lax'; });
  const errs = [];
  page.on('pageerror', (e) => errs.push(e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__play && window.__play.baked && window.__play.snaps() > 10, null, { timeout: 600000 });
  await page.evaluate(() => { document.getElementById('lock').hidden = true; for (const e of document.querySelectorAll('.dev')) e.style.display = 'none'; });
  let first = null;
  for (let i = 0; i < 3000 && !first; i++) {
    first = fs.readFileSync(log, 'utf8').match(/fire demo: petrol: .*/);
    if (!first) await sleep(100);
  }
  if (!first) throw new Error('no fire demo');
  console.log(first[0]);
  const heat = () => {
    const all = [...fs.readFileSync(log, 'utf8').matchAll(/fire demo: engine (\d+) °C, ([\d.]+) of the way/g)];
    const m = all[all.length - 1];
    return m ? `${m[1]} °C ${m[2]}` : '-';
  };
  const t0 = Date.now();
  fs.writeFileSync(path.join(out, 'times.txt'), '');
  while (Date.now() - t0 < SECS * 1000) {
    await page.evaluate((p) => window.__play.lookIn(0, p), PITCH);
    const s = Math.round((Date.now() - t0) / 1000);
    await page.screenshot({ path: path.join(out, `dash-${String(s).padStart(2, '0')}s.png`) });
    fs.appendFileSync(path.join(out, 'times.txt'), `${s} ${heat()}\n`);
    await sleep(1000);
  }
  console.log(JSON.stringify({ errs }));
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
