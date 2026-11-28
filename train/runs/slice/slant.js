// The 60-degree still for the owner (D-199's addition): the city zombie's left forearm as the page
// draws it, cut square across (top) and at the plane's 60-degree limit (bottom), each side turned
// to show its cut face, by the page's own cutting code (`cutGeom`, read from
// index.html). Needs train/runs/slice/forearm-mesh.json (play's `slant_still_mesh`).
//   node train/runs/slice/slant.js OUT.png
const fs = require('fs');
const path = require('path');
const { chromium } = require(process.env.PLAYWRIGHT || '/home/shane/Desktop/cs16-web/web/node_modules/playwright');
const ROOT = path.resolve(__dirname, '../../..');
const html = fs.readFileSync(path.join(ROOT, 'crates/play/web/index.html'), 'utf8');
const cut = html.slice(html.indexOf('const cutCache'), html.indexOf("// A player's body in their colour"));
const mesh = fs.readFileSync(path.join(__dirname, 'forearm-mesh.json'), 'utf8');
const out = process.argv[2] || path.join(__dirname, 'slant.png');
const page = `<!doctype html><html><body style="margin:0;background:#8fa3b5">
<div style="position:absolute;left:24px;top:16px;font:22px sans-serif;color:#1d2a33">A zombie's forearm cut through, seen from the side (left) and its cut face seen straight on (right, drawn 2.5 times its size)</div>
<div style="position:absolute;left:24px;top:120px;font:bold 30px sans-serif;color:#1d2a33">Square<br>across</div>
<div style="position:absolute;left:24px;top:440px;font:bold 30px sans-serif;color:#1d2a33">60&deg;,<br>the limit</div>
<script src="https://cdn.jsdelivr.net/npm/three@0.149.0/build/three.min.js"></script>
<script>
const T = THREE, ZOMBIE_GREEN = [0.25, 0.3, 0.24], M = ${mesh}, meshDefs = [M];
${cut}
const r = new T.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true }); r.domElement.style.display = 'block'; r.setSize(1280, 720); document.body.appendChild(r.domElement);
const scene = new T.Scene(); scene.background = new T.Color(0x9fb3c4);
scene.add(new T.HemisphereLight(0xffffff, 0x445544, 0.9)); const sun = new T.DirectionalLight(0xffffff, 0.9); sun.position.set(0.6, 1, 1.2); scene.add(sun);
const cam = new T.PerspectiveCamera(32, 1280 / 720, 0.01, 10); cam.position.set(0.04, -0.02, 1.05); cam.lookAt(0.04, -0.02, 0);
const mat = new T.MeshLambertMaterial({ vertexColors: true });
const lean = 60 * Math.PI / 180, D = -0.07; // (the cut 7 cm from the forearm's middle toward the elbow, where it is thick)
// each row: the whole forearm side-on, along x (its own axis y turned onto x), its two sides 1 cm
// apart along the cut so the cut's line shows across it; and beside it the hand's side turned so
// its cut face looks straight at the camera
function row(n, y) {
  const g = new T.Group(); g.rotation.z = -Math.PI / 2; g.position.set(-0.1, y, 0);
  for (const s of [1, -1]) {
    const pl = [n[0] * s, n[1] * s, n[2] * s, D * n[1] * s];
    const m = new T.Mesh(cutGeom(0, [pl], M.bone, false), mat);
    m.position.set(-pl[0] * 0.005, -pl[1] * 0.005, -pl[2] * 0.005);
    g.add(m);
  }
  scene.add(g);
  // (its cut face alone: the cap's triangles, the flesh and the bone, of the hand's side)
  const full = cutGeom(0, [[-n[0], -n[1], -n[2], -D * n[1]]], M.bone, false);
  const P = full.attributes.position.array, C = full.attributes.color.array, keepP = [], keepC = [];
  const isCap = (k) => [CUT_FLESH, CUT_DEEP, CUT_BONE].some((c) => Math.abs(C[k] - c[0]) < 1e-3 && Math.abs(C[k + 1] - c[1]) < 1e-3);
  for (let t = 0; t < P.length; t += 9) if (isCap(t)) for (let k = 0; k < 9; k++) { keepP.push(P[t + k]); keepC.push(C[t + k]); }
  const capG = new T.BufferGeometry();
  capG.setAttribute('position', new T.Float32BufferAttribute(keepP, 3));
  capG.setAttribute('color', new T.Float32BufferAttribute(keepC, 3));
  capG.computeVertexNormals();
  capG.translate(0, -D, 0);
  const face = new T.Mesh(capG, new T.MeshBasicMaterial({ vertexColors: true, side: T.DoubleSide }));
  face.quaternion.setFromUnitVectors(new T.Vector3(-n[0], -n[1], -n[2]).normalize(), new T.Vector3(0, 0, 1));
  // (the slope's way laid along x, so the two faces' lengths compare side by side)
  const slope = new T.Vector3(0, 1, 0).applyQuaternion(face.quaternion);
  face.quaternion.premultiply(new T.Quaternion().setFromAxisAngle(new T.Vector3(0, 0, 1), -Math.atan2(slope.y, slope.x)));
  face.position.set(0.42, y, 0); face.scale.setScalar(2.5);
  scene.add(face);
}
row([0, 1, 0], 0.1);
row([Math.sin(lean), Math.cos(lean), 0], -0.13);
r.render(scene, cam);
window.done = true;
</script></body></html>`;
(async () => {
  const b = await chromium.launch({ args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
  const p = await b.newPage({ viewport: { width: 1280, height: 720 } });
  const errs = []; p.on('pageerror', (e) => errs.push(e.message));
  await p.setContent(page);
  await p.waitForFunction(() => window.done === true, null, { timeout: 60000 });
  await p.screenshot({ path: out });
  console.log(JSON.stringify({ out, errs }));
  await b.close();
})().catch((e) => { console.error(e); process.exit(1); });
