// D-161: the game's socket as a raw client speaks it (no page): the welcome, the world's file, the
// texts, and each binary snapshot's fixed part (the moved objects' poses and every player's record,
// `Game::snapshot` in crates/play/src/main.rs). Node 22's own WebSocket; no dependencies.
'use strict';

// a player's record in the snapshot: id 2, mode 1, vehicle 2, eye 2, feet 12, yaw 4, km/h 4,
// tool 1, held 2, grabbed 1, rpm 2, gear 1, steer 1, room 2, battery 1, heat 1, hands 4 (seats.rs RECORD)
const RECORD = 43;
const STEP = 1 / 60;

// The fixed part of a snapshot: its tick, the poses sent ([x, y, z, qx, qy, qz, qw] by object id)
// and the players' records.
function parseSnapshot(buf) {
  const dv = new DataView(buf instanceof ArrayBuffer ? buf : buf.buffer, buf.byteOffset || 0, buf.byteLength);
  let o = 0;
  const tick = dv.getUint32(o, true); o += 4;
  const n = dv.getUint16(o, true); o += 2;
  const poses = new Map();
  for (let i = 0; i < n; i++) {
    const id = dv.getUint16(o, true); o += 2;
    const a = [];
    for (let k = 0; k < 7; k++) { a.push(dv.getFloat32(o, true)); o += 4; }
    poses.set(id, a);
  }
  const np = dv.getUint8(o); o += 1;
  const players = [];
  for (let i = 0; i < np; i++) {
    const b = o;
    const p = {
      id: dv.getUint16(b, true),
      mode: dv.getUint8(b + 2),
      veh: dv.getUint16(b + 3, true),
      eye: dv.getUint16(b + 5, true),
      feet: [dv.getFloat32(b + 7, true), dv.getFloat32(b + 11, true), dv.getFloat32(b + 15, true)],
      yaw: dv.getFloat32(b + 19, true),
      kmh: dv.getFloat32(b + 23, true),
      tool: dv.getUint8(b + 27),
    };
    players.push(p);
    o += RECORD;
  }
  return { tick, t: tick * STEP, poses, players };
}

// A client: `messages` every text parsed, `snaps` every snapshot parsed (with its arrival time),
// `send(obj)` a text. `open()` resolves once the welcome (and the world's file it names) is in.
class Client {
  constructor(port, label) {
    this.port = port;
    this.label = label;
    this.messages = [];
    this.snaps = [];
    this.welcome = null;
    this.world = null;
    this.closed = false;
    this.listeners = [];
  }

  open() {
    return new Promise((resolve, reject) => {
      // (a name in the address: the server refuses a socket without one, D-157's second addition)
      const ws = new WebSocket(`ws://127.0.0.1:${this.port}/ws?name=${encodeURIComponent(this.label)}`);
      ws.binaryType = 'arraybuffer';
      this.ws = ws;
      const timer = setTimeout(() => reject(new Error(`${this.label}: no welcome in 30 s`)), 30000);
      ws.onmessage = async (ev) => {
        const at = Date.now();
        if (typeof ev.data !== 'string') {
          const s = parseSnapshot(ev.data);
          s.at = at;
          this.snaps.push(s);
          if (this.snaps.length > 4000) this.snaps.shift();
          return;
        }
        const m = JSON.parse(ev.data);
        m.at = at;
        this.messages.push(m);
        for (const f of this.listeners) f(m);
        if (m.t === 'welcome') {
          this.welcome = m;
          this.you = m.you;
          if (m.world && !m.city) {
            const r = await fetch(`http://127.0.0.1:${this.port}/world/${m.world}.json`);
            this.world = await r.json();
            m.city = this.world.city;
          }
          clearTimeout(timer);
          resolve(this);
        }
      };
      ws.onerror = (e) => reject(new Error(`${this.label}: ${e.message || 'socket error'}`));
      ws.onclose = () => { this.closed = true; };
    });
  }

  send(obj) { if (this.ws && this.ws.readyState === 1) this.ws.send(JSON.stringify(obj)); }
  close() { if (this.ws) this.ws.close(); }
  last() { return this.snaps[this.snaps.length - 1] || null; }
  // the latest names message
  names() { for (let i = this.messages.length - 1; i >= 0; i--) if (this.messages[i].t === 'names') return this.messages[i]; return null; }
}

module.exports = { parseSnapshot, Client, RECORD, STEP };
