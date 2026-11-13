//! The v4 jeep (the owner, 2026-11-02: "the jeep3 is interesting and i like where its going ...
//! i think the jeep3 too easily gets damage and stuck, but i still like the concept so far").
//! The v3's points and beams, built round a ladder frame: two steel rails the whole length
//! with crossmembers, and ahead of them the crumple zone, the bumper on two crush cans and the
//! grille. The engine sits on the frame behind its front crossmember; shoved back, it runs on
//! limping, and only its block crushed stops it ([`EngineHurt::Limp`]). Stronger springs,
//! links and their brackets, bigger wheels, more ground under it, a skid plate under the
//! engine, and the tub's sides down to a sill at bumper height, so a car hitting its side
//! meets its side.
//!
//! Its points keep the v3's names where they are the same part (`bf1lo` the bumper, `hofl` a
//! hub, `e000` the engine, `tfl1` the tub's floor, `seatl` a seat), so the same tests and the
//! game's seat read both.

use glam::Vec3;

use super::stuff::{CAGE, GLASS, GRILLE, POST, SKIN, TUB};
use super::{BeamBody, Brace, Builder, Drivetrain, EngineHurt, Stuff};

const fn s(k: f32, c: f32, deform: f32, breaks: f32) -> Stuff {
    Stuff {
        k,
        c,
        deform,
        breaks,
    }
}

/// The frame's rails, from the engine's front mounts back to the rear axle: they carry the
/// engine and the axles and are not where a crash is taken up.
pub const RAIL4: Stuff = s(4.0e6, 1500.0, 160.0e3, 800.0e3);
/// The rails' last stretch ahead of the engine's front mounts: gives once the cans are spent.
pub const RAIL4_NOSE: Stuff = s(4.0e6, 1500.0, 55.0e3, 600.0e3);
/// Behind the rear axle, to the rear bumper.
pub const RAIL4_TAIL: Stuff = s(3.0e6, 500.0, 50.0e3, 400.0e3);
pub const CROSS4: Stuff = s(3.0e6, 1200.0, 80.0e3, 400.0e3);
/// The crush cans between the rails' ends and the bumper: the crumple zone.
pub const CAN: Stuff = s(3.0e6, 2500.0, 25.0e3, 250.0e3);
pub const BUMPER4: Stuff = s(2.0e6, 600.0, 25.0e3, 200.0e3);
/// The tub on the frame, and the sill out on its outriggers: what gives to a side hit.
pub const MOUNT4: Stuff = s(6.0e5, 300.0, 30.0e3, 150.0e3);
pub const OUTRIGGER: Stuff = s(6.0e5, 250.0, 12.0e3, 80.0e3);
/// A block of steel: it bends only crushed (the v3's never bends).
pub const ENGINE4: Stuff = s(6.0e6, 2500.0, 150.0e3, f32::INFINITY);
pub const ENGINE_MOUNT4: Stuff = s(1.2e6, 500.0, 45.0e3, 150.0e3);
pub const SKID: Stuff = s(8.0e5, 300.0, 40.0e3, 200.0e3);
pub const AXLE4: Stuff = s(6.0e6, 2500.0, 350.0e3, f32::INFINITY);
pub const LINK4: Stuff = s(4.0e6, 2000.0, 140.0e3, 400.0e3);
/// What holds the links and the springs to the frame.
pub const BRACKET: Stuff = s(3.0e6, 1200.0, 90.0e3, 400.0e3);

/// Its engine's damage: whole until shoved 1 cm back on the frame, limping at 35% from 3.5 cm
/// on, and dead only with its block crushed (one of its beams bent 4% to 20% shorter). (It
/// was 3 and 12 cm: 70 km/h into a wall shoved it 2.4 cm and it ran whole; the owner,
/// 2026-11-02: "yes 70km/h crash on jeep4 should cost it power", D-49.)
pub const LIMP: EngineHurt = EngineHurt::Limp {
    ok: 0.01,
    limp_at: 0.035,
    limp: 0.35,
    crush_ok: 0.04,
    crush_dead: 0.20,
};

/// The wheels' radius, m.
const WHEEL: f32 = 0.40;
/// What braces a hub's inner point and ties the axle's points off its line (D-60): softer
/// than the axle's own beams, which on these points' masses the solver would soften.
const HUB_BRACE: Stuff = s(2.0e6, 800.0, 350.0e3, f32::INFINITY);

/// The v4 jeep. Its points are placed against the ground under its middle (y up, z forward,
/// x to its left), standing at its ride height; `heading` in radians.
pub fn jeep4(at: Vec3, heading: f32) -> BeamBody {
    let mut b = Builder::new();
    let sides = [("l", 1.0f32), ("r", -1.0f32)];
    let other = |s: &str| if s == "l" { "r" } else { "l" };
    // --- the ladder frame: two rails, each a truss of a top and a bottom line ---
    // (the front crossmember at 1.62, the engine's mounts at 1.40 and 1.10, the firewall at
    // 0.75, the rear axle at -1.10, the rear crossmember at -1.42)
    let st = [1.62f32, 1.40, 1.10, 0.75, 0.25, -0.25, -0.75, -1.10, -1.42];
    let (rail_lo, rail_hi, rail_x) = (0.46f32, 0.62f32, 0.44f32);
    for (s, sx) in sides {
        for (i, &z) in st.iter().enumerate() {
            // (heavy enough that the solver leaves their beams stiff: a rail that stretches
            // before it bends gives a crash back as a bounce)
            let m = if i == 0 { 12.0 } else { 10.0 };
            b.node(&format!("rb{s}{i}"), [sx * rail_x, rail_lo, z], m, 0.05);
            b.node(&format!("rt{s}{i}"), [sx * rail_x, rail_hi, z], m, 0.05);
        }
    }
    let rail = |z: f32| {
        if z > 1.45 {
            RAIL4_NOSE
        } else if z < -1.15 {
            RAIL4_TAIL
        } else {
            RAIL4
        }
    };
    let rb = |b: &Builder, s: &str, i: usize| b.n(&format!("rb{s}{i}"));
    let rt = |b: &Builder, s: &str, i: usize| b.n(&format!("rt{s}{i}"));
    for (s, _) in sides {
        for i in 0..st.len() {
            let (bi, ti) = (rb(&b, s, i), rt(&b, s, i));
            b.beam(bi, ti, rail(st[i]));
            if i + 1 < st.len() {
                let m = rail((st[i] + st[i + 1]) * 0.5);
                let (bj, tj) = (rb(&b, s, i + 1), rt(&b, s, i + 1));
                b.braced([bi, bj, tj, ti], m);
            }
        }
    }
    // the crossmembers, each a braced square across, and the frame braced across between them
    // underneath (so it does not lozenge); the front one (the radiator's support) stands
    // between the crumple zone and the engine
    for i in 0..st.len() {
        let (bl, tl, br, tr) = (
            rb(&b, "l", i),
            rt(&b, "l", i),
            rb(&b, "r", i),
            rt(&b, "r", i),
        );
        if [0, 2, 3, 5, 6, 8].contains(&i) {
            b.braced([bl, br, tr, tl], CROSS4);
        }
        if i + 1 < st.len() {
            let m = if st[i + 1] < -1.15 {
                RAIL4_TAIL
            } else {
                CROSS4
            };
            let (bl2, br2) = (rb(&b, "l", i + 1), rb(&b, "r", i + 1));
            b.beam(bl, br2, m);
            b.beam(br, bl2, m);
        }
    }
    // --- the bumpers ---
    // (each a box two rows deep: a lattice in one plane folds out of it)
    for (j, x) in [0.82f32, 0.44, -0.44, -0.82].iter().enumerate() {
        // (its back row on the cans heavier, as the rails' ends: the cans stay stiff)
        let back = if j == 1 || j == 2 { 8.0 } else { 4.0 };
        b.node(&format!("bf{j}lo"), [*x, rail_lo, 2.00], 3.0, 0.05);
        b.node(&format!("bf{j}hi"), [*x, rail_hi + 0.02, 2.00], 3.0, 0.05);
        b.node(&format!("bf{j}lb"), [*x, rail_lo, 1.90], back, 0.05);
        b.node(&format!("bf{j}hb"), [*x, rail_hi + 0.02, 1.90], back, 0.05);
        b.node(&format!("bb{j}lo"), [*x * 0.9, rail_lo, -1.62], 3.0, 0.05);
        b.node(&format!("bb{j}hi"), [*x * 0.9, rail_hi, -1.62], 3.0, 0.05);
        b.node(&format!("bb{j}lb"), [*x * 0.9, rail_lo, -1.53], 3.0, 0.05);
        b.node(&format!("bb{j}hb"), [*x * 0.9, rail_hi, -1.53], 3.0, 0.05);
    }
    for p in ["bf", "bb"] {
        let q = |b: &Builder, j: usize, k: &str| b.n(&format!("{p}{j}{k}"));
        for j in 0..4 {
            let box_end = [
                q(&b, j, "lo"),
                q(&b, j, "lb"),
                q(&b, j, "hb"),
                q(&b, j, "hi"),
            ];
            b.braced(box_end, BUMPER4);
        }
        for j in 0..3 {
            let front = [
                q(&b, j, "lo"),
                q(&b, j + 1, "lo"),
                q(&b, j + 1, "hi"),
                q(&b, j, "hi"),
            ];
            b.braced(front, BUMPER4);
            b.quad(front, "steel");
            let back = [
                q(&b, j, "lb"),
                q(&b, j + 1, "lb"),
                q(&b, j + 1, "hb"),
                q(&b, j, "hb"),
            ];
            b.braced(back, BUMPER4);
            let top = [
                q(&b, j, "hi"),
                q(&b, j + 1, "hi"),
                q(&b, j + 1, "hb"),
                q(&b, j, "hb"),
            ];
            b.braced(top, BUMPER4);
            b.quad(top, "steel");
            let bottom = [
                q(&b, j, "lo"),
                q(&b, j + 1, "lo"),
                q(&b, j + 1, "lb"),
                q(&b, j, "lb"),
            ];
            b.braced(bottom, BUMPER4);
        }
    }
    // the front bumper on its crush cans: its back row braced straight back to the rails'
    // ends (one stretch, many beams: the same crush force from beams in parallel, each
    // weaker, stores less to spring back with), across to the other rail so they fold back,
    // not aside, and out to the bumper's ends
    for (j, s) in [(1usize, "l"), (2, "r")] {
        let (lo, hi) = (b.n(&format!("bf{j}lb")), b.n(&format!("bf{j}hb")));
        let (r0, t0) = (rb(&b, s, 0), rt(&b, s, 0));
        b.braced([lo, r0, t0, hi], CAN);
        let o = other(s);
        b.beam(lo, rb(&b, o, 0), CAN);
        b.beam(hi, rt(&b, o, 0), CAN);
        let e = if j == 1 { 0 } else { 3 };
        let (elo, ehi) = (b.n(&format!("bf{e}lb")), b.n(&format!("bf{e}hb")));
        b.beam(elo, r0, CAN);
        b.beam(ehi, t0, CAN);
        b.beam(elo, t0, CAN);
    }
    // the rear bumper straight on the rails' ends (the tail's rails give behind the axle)
    let end = st.len() - 1;
    for (j, s) in [(1usize, "l"), (2, "r")] {
        let (lo, hi) = (b.n(&format!("bb{j}lb")), b.n(&format!("bb{j}hb")));
        let (r8, t8) = (rb(&b, s, end), rt(&b, s, end));
        b.braced([lo, r8, t8, hi], BUMPER4);
        let (flo, fhi) = (b.n(&format!("bb{j}lo")), b.n(&format!("bb{j}hi")));
        b.beam(flo, r8, BUMPER4);
        b.beam(fhi, t8, BUMPER4);
        let o = if j == 1 { 0 } else { 3 };
        let (olo, ohi) = (b.n(&format!("bb{o}lb")), b.n(&format!("bb{o}hb")));
        b.beam(olo, r8, BUMPER4);
        b.beam(ohi, t8, BUMPER4);
        b.beam(olo, t8, BUMPER4);
    }
    // --- the skid plate: under the engine from the front crossmember to the firewall, its
    // middle a line of points between the rails' bottoms, slippery steel ---
    for i in 0..4 {
        let k = b.node(&format!("sk{i}"), [0.0, rail_lo - 0.03, st[i]], 3.0, 0.04);
        b.beam(k, rb(&b, "l", i), SKID);
        b.beam(k, rb(&b, "r", i), SKID);
        b.beam(k, rt(&b, "l", i), SKID);
        b.beam(k, rt(&b, "r", i), SKID);
        if i > 0 {
            let p = b.n(&format!("sk{}", i - 1));
            b.beam(k, p, SKID);
            b.beam(k, rb(&b, "l", i - 1), SKID);
            b.beam(k, rb(&b, "r", i - 1), SKID);
            b.beam(p, rb(&b, "l", i), SKID);
            b.beam(p, rb(&b, "r", i), SKID);
            b.quad([rb(&b, "l", i - 1), p, k, rb(&b, "l", i)], "steel");
            b.quad([p, rb(&b, "r", i - 1), rb(&b, "r", i), k], "steel");
        }
    }
    // --- the tub: a floor on the frame, sides from a sill at bumper height to the top ---
    let tz = [0.72f32, 0.25, -0.25, -0.68, -1.50];
    let (sill_y, floor_y, top_y, tub_x) = (rail_lo, 0.70f32, 1.16f32, 0.82f32);
    for (s, sx) in sides {
        for (i, &z) in tz.iter().enumerate() {
            b.node(&format!("tf{s}{i}"), [sx * tub_x, floor_y, z], 10.0, 0.05);
            b.node(&format!("tt{s}{i}"), [sx * tub_x, top_y, z], 5.0, 0.05);
            // (the sill between the wheels only)
            if i < 4 {
                b.node(&format!("ts{s}{i}"), [sx * tub_x, sill_y, z], 6.0, 0.05);
            }
        }
    }
    for (s, _) in sides {
        let n = |b: &Builder, p: &str, i: usize| b.n(&format!("{p}{s}{i}"));
        for i in 0..tz.len() - 1 {
            let q = [
                n(&b, "tf", i),
                n(&b, "tf", i + 1),
                n(&b, "tt", i + 1),
                n(&b, "tt", i),
            ];
            b.braced(q, TUB);
            b.quad(q, "olive");
        }
        for i in 0..3 {
            let q = [
                n(&b, "ts", i),
                n(&b, "ts", i + 1),
                n(&b, "tf", i + 1),
                n(&b, "tf", i),
            ];
            b.braced(q, TUB);
            b.quad(q, "olive");
        }
        // the sill out on outriggers from the rails, as a ladder frame carries its body
        for i in 0..4 {
            let (ts, tf) = (n(&b, "ts", i), n(&b, "tf", i));
            let j = nearest(&st, tz[i], 1)[0];
            b.beam(ts, rb(&b, s, j), OUTRIGGER);
            b.beam(ts, rt(&b, s, j), OUTRIGGER);
            b.beam(tf, rb(&b, s, j), OUTRIGGER);
        }
    }
    for i in 0..tz.len() {
        let n = |b: &Builder, p: &str, s: &str| b.n(&format!("{p}{s}{i}"));
        let (fl, fr, tl, tr) = (
            n(&b, "tf", "l"),
            n(&b, "tf", "r"),
            n(&b, "tt", "l"),
            n(&b, "tt", "r"),
        );
        b.beam(fl, fr, TUB);
        b.beam(fl, tr, TUB);
        b.beam(fr, tl, TUB);
        if i == 0 || i == tz.len() - 1 {
            // the firewall and the tailgate
            b.braced([fl, fr, tr, tl], TUB);
            b.quad([fl, fr, tr, tl], "olive");
        }
        if i + 1 < tz.len() {
            let (fl2, fr2) = (b.n(&format!("tfl{}", i + 1)), b.n(&format!("tfr{}", i + 1)));
            b.beam(fl, fr2, TUB);
            b.beam(fr, fl2, TUB);
            b.quad([fl, fr, fr2, fl2], "dark");
        }
    }
    // its tail lamps on the tailgate's top corners (D-64)
    let last = tz.len() - 1;
    let gate = ["tfl", "tfr", "ttr", "ttl"].map(|p| b.n(&format!("{p}{last}")));
    for sx in [1.0f32, -1.0] {
        let at = [sx * 0.68, 0.98, tz[last]];
        b.lamp(gate, at, [0.06, 0.075], 4, [0.0, 0.0, -1.0], "lamp_tail");
    }
    // the tub on the frame: each floor point to the rail's two nearest stations
    for (s, _) in sides {
        for (i, &z) in tz.iter().enumerate() {
            let f = b.n(&format!("tf{s}{i}"));
            for j in nearest(&st, z, 2) {
                b.beam(f, rt(&b, s, j), MOUNT4);
                b.beam(f, rb(&b, s, j), MOUNT4);
            }
        }
    }
    // --- the windscreen's frame and the roll bar ---
    for (s, sx) in sides {
        b.node(
            &format!("ws{s}"),
            [sx * 0.76, top_y + 0.47, 0.66],
            3.0,
            0.04,
        );
        b.node(
            &format!("rb{s}"),
            [sx * 0.76, top_y + 0.54, -0.62],
            4.0,
            0.05,
        );
    }
    let (wsl, wsr) = (b.n("wsl"), b.n("wsr"));
    let (cl, cr) = (b.n("ttl0"), b.n("ttr0"));
    b.beam(wsl, cl, POST);
    b.beam(wsr, cr, POST);
    b.beam(wsl, wsr, POST);
    b.beam(wsl, cr, GLASS);
    b.beam(wsr, cl, GLASS);
    b.beam(wsl, b.n("ttl1"), POST);
    b.beam(wsr, b.n("ttr1"), POST);
    b.quad([cl, cr, wsr, wsl], "glass");
    b.rod(wsl, cl, 0.03, "dark");
    b.rod(wsr, cr, 0.03, "dark");
    // (the frame's top is not drawn, D-153: the driver's eyes are above it, and drawn it was a
    // bar across the road ahead; its beam is as it was, the glass up to it)
    let (rbl, rbr) = (b.n("rbl"), b.n("rbr"));
    for (s, top) in [("l", rbl), ("r", rbr)] {
        let (a, c, d) = (
            b.n(&format!("tt{s}3")),
            b.n(&format!("tt{s}4")),
            b.n(&format!("tt{s}2")),
        );
        b.beam(top, a, CAGE);
        b.beam(top, c, CAGE);
        b.beam(top, d, CAGE);
        b.rod(top, a, 0.035, "dark");
        b.rod(top, c, 0.03, "dark");
    }
    b.beam(rbl, rbr, CAGE);
    b.beam(rbl, b.n("ttr3"), CAGE);
    b.beam(rbr, b.n("ttl3"), CAGE);
    b.rod(rbl, rbr, 0.035, "dark");
    // --- the nose: grille, bonnet, fenders, out over the crumple zone (the bumper pushed
    // back carries the grille with it, and the grille the bonnet's and fenders' fronts: the
    // crush shows; ending short of it, the bumper went back under them and they stood) ---
    for (s, sx) in sides {
        b.node(
            &format!("gl{s}"),
            [sx * 0.46, rail_hi + 0.08, 1.88],
            3.0,
            0.04,
        );
        b.node(&format!("gh{s}"), [sx * 0.46, 1.08, 1.88], 3.0, 0.04);
    }
    let (gll, glr, ghl, ghr) = (b.n("gll"), b.n("glr"), b.n("ghl"), b.n("ghr"));
    b.braced([gll, glr, ghr, ghl], GRILLE);
    b.quad([gll, glr, ghr, ghl], "dark");
    // its headlamps, round, at the grille's ends, drawn on it (D-64): they go where it goes
    for sx in [1.0f32, -1.0] {
        let at = [sx * 0.32, 0.93, 1.88];
        b.lamp(
            [gll, glr, ghr, ghl],
            at,
            [0.085, 0.085],
            8,
            [0.0, 0.0, 1.0],
            "lamp_head",
        );
    }
    for (s, lo, hi) in [("l", gll, ghl), ("r", glr, ghr)] {
        let (t0, t1) = (rt(&b, s, 0), rt(&b, s, 1));
        let j = if s == "l" { 1 } else { 2 };
        b.beam(lo, b.n(&format!("bf{j}hb")), MOUNT4);
        b.beam(lo, b.n(&format!("bf{j}lb")), MOUNT4);
        b.beam(lo, t0, GRILLE);
        b.beam(lo, t1, GRILLE);
        b.beam(hi, t0, GRILLE);
    }
    let hx = [0.58f32, 0.0, -0.58];
    let hz = [0.80f32, 1.33, 1.86];
    for (i, &z) in hz.iter().enumerate() {
        for (j, &x) in hx.iter().enumerate() {
            let y = if j == 1 { 1.19 } else { 1.16 } - if i == 2 { 0.04 } else { 0.0 };
            b.node(&format!("h{i}{j}"), [x, y, z], 2.5, 0.04);
        }
    }
    // (and under it its inner frame, 5 cm down: a flat lattice of beams sags under its own
    // weight, a plate two layers deep does not)
    for (i, &z) in hz.iter().enumerate() {
        for (j, &x) in hx.iter().enumerate() {
            let y = if j == 1 { 1.14 } else { 1.11 } - if i == 2 { 0.04 } else { 0.0 };
            b.node(&format!("u{i}{j}"), [x * 0.95, y, z], 1.0, 0.0);
        }
    }
    for i in 0..3 {
        for j in 0..3 {
            let (h, u) = (b.n(&format!("h{i}{j}")), b.n(&format!("u{i}{j}")));
            b.beam(h, u, SKIN);
            for (di, dj) in [(1usize, 0usize), (0, 1)] {
                if i + di < 3 && j + dj < 3 {
                    let (h2, u2) = (
                        b.n(&format!("h{}{}", i + di, j + dj)),
                        b.n(&format!("u{}{}", i + di, j + dj)),
                    );
                    b.braced([h, h2, u2, u], SKIN);
                }
            }
        }
    }
    for i in 0..2 {
        for j in 0..2 {
            let q = [
                b.n(&format!("h{i}{j}")),
                b.n(&format!("h{i}{}", j + 1)),
                b.n(&format!("h{}{}", i + 1, j + 1)),
                b.n(&format!("h{}{j}", i + 1)),
            ];
            b.braced(q, SKIN);
            b.quad(q, "olive");
            let u = [
                b.n(&format!("u{i}{j}")),
                b.n(&format!("u{i}{}", j + 1)),
                b.n(&format!("u{}{}", i + 1, j + 1)),
                b.n(&format!("u{}{j}", i + 1)),
            ];
            b.braced(u, SKIN);
        }
    }
    // the bonnet's back edge on the cowl, its front on the grille
    for k in 0..3 {
        let (h, u) = (b.n(&format!("h0{k}")), b.n(&format!("u0{k}")));
        b.beam(h, cl, SKIN);
        b.beam(h, cr, SKIN);
        b.beam(u, cl, SKIN);
        b.beam(u, cr, SKIN);
        b.beam(u, b.n("tfl0"), SKIN);
        b.beam(u, b.n("tfr0"), SKIN);
    }
    let (h20, h21, h22) = (b.n("h20"), b.n("h21"), b.n("h22"));
    b.beam(h20, ghl, GRILLE);
    b.beam(h21, ghl, GRILLE);
    b.beam(h21, ghr, GRILLE);
    b.beam(h22, ghr, GRILLE);
    for (s, sx) in sides {
        for (i, &z) in hz.iter().enumerate() {
            b.node(&format!("fi{s}{i}"), [sx * 0.57, 0.96, z], 2.0, 0.04);
            b.node(&format!("fo{s}{i}"), [sx * 0.92, 0.96, z], 2.0, 0.04);
        }
    }
    for (s, _) in sides {
        let side = if s == "l" { 0 } else { 2 };
        for i in 0..hz.len() {
            let (fi, fo, hh) = (
                b.n(&format!("fi{s}{i}")),
                b.n(&format!("fo{s}{i}")),
                b.n(&format!("h{i}{side}")),
            );
            b.beam(fi, fo, SKIN);
            b.beam(fi, hh, SKIN);
            if i + 1 < hz.len() {
                let (fi2, fo2, hh2) = (
                    b.n(&format!("fi{s}{}", i + 1)),
                    b.n(&format!("fo{s}{}", i + 1)),
                    b.n(&format!("h{}{side}", i + 1)),
                );
                b.braced([fi, fi2, fo2, fo], SKIN);
                b.quad([fi, fi2, fo2, fo], "olive");
                b.braced([fi, fi2, hh2, hh], SKIN);
                b.quad([fi, fi2, hh2, hh], "olive");
            }
            // held up off the rails
            let t = rt(&b, s, [3usize, 2, 1][i]);
            b.beam(fi, t, SKIN);
            b.beam(fo, t, SKIN);
        }
        // the fenders' backs on the tub, their fronts on the grille
        let (fi0, fo0) = (b.n(&format!("fi{s}0")), b.n(&format!("fo{s}0")));
        let (tt0, tf0) = (b.n(&format!("tt{s}0")), b.n(&format!("tf{s}0")));
        b.beam(fo0, tt0, MOUNT4);
        b.beam(fo0, tf0, MOUNT4);
        b.beam(fi0, tt0, MOUNT4);
        let (fi2, fo2) = (b.n(&format!("fi{s}2")), b.n(&format!("fo{s}2")));
        let (gl, gh) = (b.n(&format!("gl{s}")), b.n(&format!("gh{s}")));
        b.beam(fi2, gl, SKIN);
        b.beam(fi2, gh, SKIN);
        b.beam(fo2, gl, SKIN);
    }
    // --- the engine: a block on the frame, behind the front crossmember ---
    let mut eng = Vec::new();
    for (k, x) in [0.28f32, -0.28].iter().enumerate() {
        for (m, y) in [0.66f32, 1.02].iter().enumerate() {
            for (n, z) in [0.95f32, 1.45].iter().enumerate() {
                eng.push(b.node(&format!("e{k}{m}{n}"), [*x, *y, *z], 24.0, 0.06));
            }
        }
    }
    b.block(&eng, ENGINE4);
    b.engine(&eng);
    // (and solid: the bonnet folded down through it, the engine standing up out of the fold)
    b.solid([
        eng[0], eng[1], eng[2], eng[3], eng[4], eng[5], eng[6], eng[7],
    ]);
    let e = |k: usize, m: usize, n: usize| eng[k * 4 + m * 2 + n];
    // its feet on the frame behind the front crossmember: the front ones at the second
    // station, the back ones either side of the front axle's
    for (k, s) in [(0usize, "l"), (1, "r")] {
        let o = other(s);
        for (n, stations) in [(1usize, &[1usize][..]), (0, &[2usize, 3][..])] {
            for &i in stations {
                for t in [rt(&b, s, i), rt(&b, o, i), rb(&b, s, i), rb(&b, o, i)] {
                    b.beam(e(k, 0, n), t, ENGINE_MOUNT4);
                }
            }
        }
    }
    for q in [
        [e(0, 0, 0), e(0, 0, 1), e(0, 1, 1), e(0, 1, 0)],
        [e(1, 0, 0), e(1, 0, 1), e(1, 1, 1), e(1, 1, 0)],
        [e(0, 1, 0), e(0, 1, 1), e(1, 1, 1), e(1, 1, 0)],
        [e(0, 0, 1), e(1, 0, 1), e(1, 1, 1), e(0, 1, 1)],
    ] {
        b.quad(q, "dark");
    }
    // --- seats and the spare at the back ---
    for (s, sx) in sides {
        let seat = b.node(
            &format!("seat{s}"),
            [sx * 0.38, floor_y + 0.35, -0.15],
            45.0,
            0.0,
        );
        for n in [
            format!("tf{s}1"),
            format!("tf{s}2"),
            format!("rt{s}4"),
            format!("rt{s}5"),
        ] {
            let t = b.n(&n);
            b.beam(seat, t, MOUNT4);
        }
    }
    let spare = b.node("spare", [0.0, 1.04, -1.68], 22.0, 0.3);
    for n in ["ttl4", "ttr4", "tfl4", "tfr4"] {
        let t = b.n(n);
        b.beam(spare, t, MOUNT4);
    }
    // --- the axles: solid, each on two trailing links from brackets below the hubs, two
    // upper links in a V (as the v3's, D-39) ---
    for (a, z, link_st, axle_st) in [("f", 1.10f32, 3usize, 2usize), ("r", -1.10, 6, 7)] {
        let toward = if a == "f" { 1.0 } else { -1.0 };
        let mut hubs = Vec::new();
        for (s, sx) in sides {
            let o = b.node(&format!("ho{a}{s}"), [sx * 0.84, WHEEL, z], 22.0, 0.34);
            let i = b.node(&format!("hi{a}{s}"), [sx * 0.58, WHEEL, z], 16.0, 0.0);
            hubs.push((s, o, i));
        }
        let da = b.node(
            &format!("da{a}"),
            [0.0, WHEEL - 0.10, z + 0.10 * toward],
            18.0,
            0.06,
        );
        let db = b.node(
            &format!("db{a}"),
            [0.0, WHEEL + 0.14, z - 0.10 * toward],
            5.0,
            0.0,
        );
        let ids: Vec<u32> = hubs
            .iter()
            .flat_map(|&(_, o, i)| [o, i])
            .chain([da, db])
            .collect();
        b.block(&ids, AXLE4);
        let (_, ol, _) = hubs[0];
        let (_, or, _) = hubs[1];
        b.rod(ol, or, 0.05, "dark");
        // each hub braced off the axle's line (D-60): hung on it alone, standing, the outer
        // hub points rose 26 mm and swung 22 to 26 mm along the car, the front wheels toed in
        // 5.4° and the rear out 4.8°
        if !super::old_handling() {
            b.brace_axle(
                a,
                [hubs[0], hubs[1]],
                da,
                db,
                Brace {
                    ahead: 0.16 * toward,
                    under: 0.14,
                    mass: 5.0,
                    outer: AXLE4,
                    inner: HUB_BRACE,
                    tie: HUB_BRACE,
                    shift: 5.0,
                },
            );
        }
        for &(s, _, i) in &hubs {
            let sx = if s == "l" { 1.0 } else { -1.0 };
            let o = other(s);
            let p = b.node(
                &format!("lp{a}{s}"),
                [sx * 0.48, WHEEL - 0.08, st[link_st]],
                5.0,
                0.04,
            );
            for t in [
                rb(&b, s, link_st),
                rt(&b, s, link_st),
                rb(&b, s, link_st - 1),
                rb(&b, s, link_st + 1),
                rb(&b, o, link_st),
            ] {
                b.beam(p, t, BRACKET);
            }
            b.beam(i, p, LINK4);
            b.rod(i, p, 0.025, "dark");
        }
        for s in ["l", "r"] {
            let t = rt(&b, s, link_st);
            b.beam(db, t, LINK4);
            b.rod(db, t, 0.02, "dark");
        }
        // the springs, from each inner hub up to a perch braced to the frame
        for &(s, _, i) in &hubs {
            let sx = if s == "l" { 1.0 } else { -1.0 };
            let o = other(s);
            // (5 kg: at 2 kg the solver softened its brackets and its spring with them, to 30
            // kN/m, and its frame stood 0.577 m up, built 0.620)
            let perch = b.node(&format!("perch{a}{s}"), [sx * 0.58, 0.90, z], 5.0, 0.0);
            for t in [
                rt(&b, s, axle_st),
                rt(&b, s, axle_st - 1),
                rt(&b, s, axle_st + 1),
                rb(&b, s, axle_st),
                rt(&b, o, axle_st),
                rb(&b, o, axle_st),
            ] {
                b.beam(perch, t, BRACKET);
            }
            b.rod(i, perch, 0.04, "steel");
        }
    }
    // the springs' loads: what each axle carries, from where the mass lies
    let mass: f32 = b.nodes.iter().map(|n| n.m).sum();
    let zc = b.nodes.iter().map(|n| n.m * n.x.z).sum::<f32>() / mass;
    let front_share = ((zc + 1.10) / 2.20).clamp(0.2, 0.8);
    let unsprung = |b: &Builder, a: &str| -> f32 {
        ["ho", "hi", "kh", "kv"]
            .iter()
            .flat_map(|h| ["l", "r"].map(|s| format!("{h}{a}{s}")))
            .chain([format!("da{a}"), format!("db{a}")])
            .filter_map(|n| b.names.get(&n).map(|&i| b.nodes[i as usize].m))
            .sum()
    };
    for (a, share) in [("f", front_share), ("r", 1.0 - front_share)] {
        let load = ((mass * share - unsprung(&b, a)) * 9.81 / 2.0).max(0.0);
        for s in ["l", "r"] {
            let (i, p) = (b.n(&format!("hi{a}{s}")), b.n(&format!("perch{a}{s}")));
            b.spring(p, i, 42000.0, 2800.0, load, 0.12, 0.14);
        }
        for s in ["l", "r"] {
            let (o, i) = (b.n(&format!("ho{a}{s}")), b.n(&format!("hi{a}{s}")));
            b.wheel(i, o, WHEEL, 0.28, a == "f", true, 1.0);
        }
    }
    for n in 0..b.nodes.len() as u32 {
        b.set_mu(n, 0.5);
    }
    // (the skid plate and the frame's bottom ahead of the firewall slide: a bent nose let down
    // on its plate does not dig in)
    for i in 0..4 {
        let k = b.n(&format!("sk{i}"));
        b.set_mu(k, 0.3);
        for s in ["l", "r"] {
            let r = rb(&b, s, i);
            b.set_mu(r, 0.3);
        }
    }
    let drive = Drivetrain {
        torque: 205.0,
        idle: 750.0,
        redline: 4800.0,
        ratios: vec![3.6, 2.1, 1.45, 1.05, 0.82],
        reverse: -3.6,
        final_drive: 5.3,
        shift: [4000.0, 1900.0],
        brake: 1700.0,
        hand_brake: 3200.0,
        rear_brake: 1.0,
        steer: 32f32.to_radians(),
    };
    let mut body = b.build(["rtl4", "rtr4", "rtl6", "rtr6"], drive, at, heading);
    body.engine_hurt = LIMP;
    body
}

/// The `n` stations of `st` nearest `z`, nearest first.
fn nearest(st: &[f32], z: f32, n: usize) -> Vec<usize> {
    let mut near: Vec<(f32, usize)> = st
        .iter()
        .enumerate()
        .map(|(j, &zz)| ((zz - z).abs(), j))
        .collect();
    near.sort_by(|a, c| a.0.total_cmp(&c.0));
    near.into_iter().take(n).map(|(_, j)| j).collect()
}

#[cfg(test)]
mod tests;
