const { chromium } = require('/home/shane/Desktop/cs16-web/web/node_modules/playwright');
(async () => {
  const b = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const p = await b.newPage();
  // (a name, as every page needs one to join now, D-157's second addition)
  await p.addInitScript(() => { try { localStorage.setItem('gm-name', 'pagecheck'); } catch (e) { /* none kept */ } document.cookie = 'gm-name=pagecheck; path=/; max-age=86400; SameSite=Lax'; });
  const errs = [];
  p.on('pageerror', (e) => errs.push(e.message));
  await p.goto(`http://127.0.0.1:${process.argv[2]}/`);
  await p.waitForFunction(() => window.__play && window.__play.snaps && window.__play.snaps() > 10, null, { timeout: 200000 });
  await new Promise((r) => setTimeout(r, 4000));
  console.log('snaps', await p.evaluate(() => window.__play.snaps()), 'errors', JSON.stringify(errs));
  await b.close();
})();
