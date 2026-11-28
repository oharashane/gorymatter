// D-183: the robots' bodies in a studio, standing (arms down), each from the front, its side, the
// back and three-quarter, for the owner to pick a model by eye. No game server: the body files
// are read here and drawn by three.js 0.149 (the game page's) in headless Chromium.
//   node train/runs/robots/studio.js OUTDIR LABEL=bodies/FILE.gmbd [LABEL=FILE ...]
// Writes OUTDIR/<label>-<view>.png (800 x 1000). POSE=walk draws a mid-stride pose instead; EYES=1
// draws the unlit eyes (14, 6, 6) red, to see where they are.
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const [, , out, ...specs] = process.argv;

function parse(text) {
  const lines = text.split('\n').map((l) => l.trim()).filter(Boolean);
  const head = lines[0].split(/\s+/);
  const body = { name: head[head.indexOf('name') + 1], pelvis: +head[head.indexOf('pelvis_height') + 1], parts: [] };
  let i = 1;
  while (i < lines.length) {
    const w = lines[i].split(/\s+/);
    if (w[0] !== 'part') { i++; continue; }
    const at = (k, n) => w.slice(w.indexOf(k) + 1, w.indexOf(k) + 1 + n).map(Number);
    const part = { role: w[1], centre: at('centre', 3), joint: at('joint', 3), v: [], c: [], f: [] };
    const nv = +w[w.indexOf('vertices') + 1], nf = +w[w.indexOf('faces') + 1];
    for (let k = 0; k < nv; k++) { const q = lines[i + 1 + k].split(/\s+/).map(Number); part.v.push(q[1], q[2], q[3]); if (process.env.EYES === '1' && q[4] === 14 && q[5] === 6 && q[6] === 6) part.c.push(1, 0.08, 0.04); else part.c.push(q[4] / 255, q[5] / 255, q[6] / 255); }
    for (let k = 0; k < nf; k++) { const q = lines[i + 1 + nv + k].split(/\s+/).map(Number); part.f.push(q[1], q[2], q[3]); }
    body.parts.push(part);
    i += 1 + nv + nf;
  }
  return body;
}

const PAGE = `<!doctype html><html><head><meta charset="utf-8"><style>html,body{margin:0;background:#000;overflow:hidden}
#label{position:absolute;left:18px;top:14px;font:600 22px/1.3 system-ui,sans-serif;color:#e8eaee;text-shadow:0 1px 3px #000}</style></head>
<body><div id="label"></div><script src="https://cdn.jsdelivr.net/npm/three@0.149.0/build/three.min.js"></script></body></html>`;

(async () => {
  fs.mkdirSync(out, { recursive: true });
  const bodies = specs.map((s) => { const [label, file] = s.split('='); return { label, body: parse(fs.readFileSync(file, 'utf8')) }; });
  const browser = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const page = await browser.newPage({ viewport: { width: 800, height: 1000 } });
  page.on('pageerror', (e) => console.log('page error:', e.message));
  await page.setContent(PAGE);
  if (process.env.CLOSE) await page.evaluate(() => { window.__close = true; });
  if (process.env.EYES) await page.evaluate(() => { window.__eyes = true; });
  await page.waitForFunction(() => !!window.THREE, null, { timeout: 60000 });
  await page.evaluate(() => {
    const T = window.THREE;
    const r = new T.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true });
    r.setSize(800, 1000); r.setPixelRatio(1);
    r.shadowMap.enabled = true; r.shadowMap.type = T.PCFSoftShadowMap;
    document.body.appendChild(r.domElement);
    const scene = new T.Scene();
    scene.background = new T.Color(0x4a4f57);
    const floor = new T.Mesh(new T.CircleGeometry(6, 64), new T.MeshLambertMaterial({ color: 0x3c4046 }));
    floor.rotation.x = -Math.PI / 2; floor.receiveShadow = true; scene.add(floor);
    scene.add(new T.HemisphereLight(0xdfe6f0, 0x50545c, 0.55));
    const key = new T.DirectionalLight(0xfff4e8, 1.9); key.position.set(-2.5, 4.5, 3.5); key.castShadow = true;
    key.shadow.mapSize.set(2048, 2048); Object.assign(key.shadow.camera, { left: -2, right: 2, top: 3, bottom: -1, near: 0.5, far: 15 });
    scene.add(key);
    const fill = new T.DirectionalLight(0xd8e4ff, 0.45); fill.position.set(3, 2, 2.5); scene.add(fill);
    const rim = new T.DirectionalLight(0xcfe0ff, 1.6); rim.position.set(1.5, 3.5, -4); scene.add(rim);
    const cam = new T.PerspectiveCamera(28, 0.8, 0.1, 50);
    window.__studio = { T, r, scene, cam, group: null };
  });
  const views = { front: 0, side: -Math.PI / 2, back: Math.PI, threequarter: Math.PI / 5 };
  for (const { label, body } of bodies) {
    await page.evaluate(([body, pose]) => {
      const { T, scene } = window.__studio;
      if (window.__studio.group) scene.remove(window.__studio.group);
      const g = new T.Group();
      const parts = {}; body.parts.forEach((p) => { parts[p.role] = p; });
      const V = (a) => new T.Vector3(a[0], a[1], a[2]);
      const B = new T.Quaternion().setFromAxisAngle(new T.Vector3(0, 0, 1), -Math.PI / 2);
      const place = {};
      for (const p of body.parts) place[p.role] = { pos: V(p.centre), rot: p.role.includes('arm') ? B.clone() : new T.Quaternion() };
      // the arms hang at the sides, the elbows a little bent; each arm turned about its shoulder
      for (const [side, s] of [['l', 1], ['r', -1]]) {
        const up = parts['upper_arm_' + side], fo = parts['forearm_' + side];
        const S = V(up.joint), E = V(fo.joint);
        const hang = new T.Quaternion().setFromAxisAngle(new T.Vector3(0, 0, 1), -s * 1.38);
        const swing = new T.Quaternion().setFromAxisAngle(new T.Vector3(1, 0, 0), pose === 'walk' ? -s * 0.25 : 0);
        const arm = swing.clone().multiply(hang);
        const elbow = new T.Quaternion().setFromAxisAngle(new T.Vector3(0, -s, 0), 0.3);
        place['upper_arm_' + side] = { pos: S.clone().add(V(up.centre).sub(S).applyQuaternion(arm)), rot: arm.clone().multiply(B) };
        const Ew = S.clone().add(E.clone().sub(S).applyQuaternion(arm));
        const fr = arm.clone().multiply(elbow);
        place['forearm_' + side] = { pos: Ew.clone().add(V(fo.centre).sub(E).applyQuaternion(fr)), rot: fr.clone().multiply(B) };
      }
      if (pose === 'walk') {
        // a stride: the left thigh forward, the right back, the knees a little bent
        for (const [side, a, k] of [['l', 0.35, 0.25], ['r', -0.25, 0.15]]) {
          const th = parts['thigh_' + side], sh = parts['shin_' + side], ft = parts['foot_' + side];
          const H = V(th.joint), K = V(sh.joint), A = V(ft.joint);
          const qt = new T.Quaternion().setFromAxisAngle(new T.Vector3(1, 0, 0), -a);
          const qs = new T.Quaternion().setFromAxisAngle(new T.Vector3(1, 0, 0), -a + k);
          place['thigh_' + side] = { pos: H.clone().add(V(th.centre).sub(H).applyQuaternion(qt)), rot: qt };
          const Kw = H.clone().add(K.clone().sub(H).applyQuaternion(qt));
          place['shin_' + side] = { pos: Kw.clone().add(V(sh.centre).sub(K).applyQuaternion(qs)), rot: qs };
          const Aw = Kw.clone().add(A.clone().sub(K).applyQuaternion(qs));
          place['foot_' + side] = { pos: Aw.clone().add(V(ft.centre).sub(A)), rot: new T.Quaternion() };
        }
      }
      let low = Infinity;
      for (const p of body.parts) {
        if (!p.f.length) continue;
        const geo = new T.BufferGeometry();
        const pos = new Float32Array(p.f.length * 3), col = new Float32Array(p.f.length * 3);
        p.f.forEach((vi, k) => { for (let a = 0; a < 3; a++) { pos[k * 3 + a] = p.v[vi * 3 + a]; col[k * 3 + a] = p.c[vi * 3 + a]; } });
        geo.setAttribute('position', new T.BufferAttribute(pos, 3));
        geo.setAttribute('color', new T.BufferAttribute(col, 3));
        geo.computeVertexNormals();
        const mat = new T.MeshPhongMaterial({ vertexColors: true, flatShading: true, shininess: 55, specular: 0x6a6e76 });
        const m = new T.Mesh(geo, mat);
        m.position.copy(place[p.role].pos); m.quaternion.copy(place[p.role].rot);
        m.castShadow = true; m.receiveShadow = true;
        g.add(m);
        // (EYES=red: the eyes lit, a red glow over each unlit eye's points, as the game draws them)
        if (window.__eyes && p.role === 'head') {
          for (const side of [1, -1]) {
            const pts = [];
            for (let k = 0; k < p.c.length; k += 3) if (Math.abs(p.c[k] - 14 / 255) < 0.002 && Math.abs(p.c[k + 1] - 6 / 255) < 0.002 && p.v[k] * side > 0) pts.push([p.v[k], p.v[k + 1], p.v[k + 2]]);
            if (!pts.length) continue;
            const c = pts.reduce((a, q) => [a[0] + q[0] / pts.length, a[1] + q[1] / pts.length, a[2] + q[2] / pts.length], [0, 0, 0]);
            const eye = new T.Mesh(new T.SphereGeometry(0.009, 10, 8), new T.MeshBasicMaterial({ color: 0xff2010 }));
            eye.position.set(c[0], c[1], c[2] + 0.004);
            const glow = new T.Mesh(new T.SphereGeometry(0.026, 12, 10), new T.MeshBasicMaterial({ color: 0xff1a08, transparent: true, opacity: 0.35, depthWrite: false, blending: T.AdditiveBlending }));
            glow.position.copy(eye.position);
            m.add(eye, glow);
          }
        }
        m.updateMatrixWorld(true);
        const bb = new T.Box3().setFromObject(m); low = Math.min(low, bb.min.y);
      }
      g.position.y = -low;
      scene.add(g);
      window.__studio.group = g;
    }, [body, process.env.POSE || 'stand']);
    for (const [view, yaw] of Object.entries(views)) {
      await page.evaluate(([yaw, text]) => {
        const { r, scene, cam } = window.__studio;
        const d = Number(window.__close ? 1.1 : 4.6), ty = window.__close ? 1.82 : 0.98;
        cam.position.set(Math.sin(yaw) * d, ty + 0.17, Math.cos(yaw) * d);
        cam.lookAt(0, ty, 0);
        r.render(scene, cam);
        document.getElementById('label').textContent = text;
      }, [yaw, `${label} · ${view}`]);
      const file = path.join(out, `${label.split(' ')[0]}-${view}.png`);
      await page.screenshot({ path: file });
      console.log('wrote', file);
    }
  }
  await browser.close();
})().catch((e) => { console.error('FAILED', e.message); process.exit(1); });
