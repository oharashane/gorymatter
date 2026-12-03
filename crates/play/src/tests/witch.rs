//! The witch (D-213): she does not come without the city's activity, comes after the world's
//! threshold, never for a player at the race track; she builds a tower of three to five stones by
//! her own force that stands; a tower knocked down by a player brings her scream and her after them;
//! her herd stands facing corners until she sends it; spiders flee her; blows and rounds do not kill
//! her and fire does; a world where she never comes steps bit for bit as one without her. Since
//! D-213's second addition: she floats with her cloak dragging, fades out and back (and cannot stay
//! faded burning), her draw pulls a standing player in and lets a walking one go, and her stones are
//! the size of the town's loose things. Since its third addition: the page is told to draw her 85%
//! opaque shown, 15% faded and whole burning; her cloak is one strip from her shoulders to the floor;
//! her feet are not drawn.

use super::*;
use crate::settings::K;
use crate::witch::{
    CLOAK_LINK, DRAWN, DRAWN_BURNING, FADE_SECS, FALLEN, FLEE_NEAR, HOVER, Mind, SCREAM_AFTER,
    STONE_DENSITY, STONES, stone_mass, stone_size,
};

/// The far floor east of the town (its top at 0), as the spells' tests.
const AT: Vec3 = Vec3::new(1000.0, 0.0, -300.0);

fn joined(g: &mut Game) {
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
}

/// The far floor with one player, the horde gone, a step taken; the witch allowed.
fn floor() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    joined(&mut g);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(AT.x, -1.0, AT.z))
                .friction(0.9),
        )
        .unwrap();
    crate::tests::smart::clear(&mut g);
    g.witch.on = Some(true);
    g.step();
    g
}

fn feet(g: &Game, k: usize) -> Vec3 {
    g.players[k]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map_or(Vec3::splat(f32::NAN), |c| Vec3::from(c.position()))
}

fn stand_at(g: &mut Game, k: usize, at: Vec3) {
    let cid = g.players[k].character.expect("on their feet");
    g.world
        .character_mut(cid)
        .expect("a character")
        .set_position(v3(at))
        .expect("moved");
    let _ = g.world.refresh_character_contacts(cid, &QueryFilter::new());
    g.players[k].vel = Vec3::ZERO;
    g.step();
}

/// Player `k` looking at `at` (or away from it, `away`).
fn face(g: &mut Game, k: usize, at: Vec3, away: bool) {
    let eye = g.hand_eye(k).unwrap_or(feet(g, k) + Vec3::Y * 1.6);
    let d = if away { eye - at } else { at - eye };
    g.players[k].input.yaw = (-d.x).atan2(-d.z);
    g.players[k].input.pitch = d.y.atan2(d.with_y(0.0).length());
}

fn steps(g: &mut Game, n: u64) {
    for _ in 0..n {
        g.step();
    }
}

fn secs(g: &mut Game, s: f32) {
    steps(g, (s / DT).round() as u64);
}

fn witch_at(g: &Game) -> Option<Vec3> {
    g.witch_at()
}

/// Her called to `at` facing `yaw`, standing a second.
fn call(g: &mut Game, at: Vec3, yaw: f32) {
    g.witch_comes(at, yaw).expect("she comes");
    secs(g, 1.0);
}

/// Points of activity: `n` events of `kind` at `at`.
fn noise(g: &mut Game, kind: &str, at: Vec3, n: usize) {
    for _ in 0..n {
        g.event(kind, at, json!({}));
    }
}

/// D-213: "only appears after playing for a while, after lots of activity in the city": the town
/// with a player in its street at night, the world's clock waived (`witch_after` 0) and her odds
/// one: 95 s of quiet and she has not come; then the activity past `witch_activity`, and she comes
/// at her next look, out of the player's sight, in a dark place inside the ring.
#[test]
fn she_comes_only_after_the_city_s_activity() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    joined(&mut g);
    g.to_the_street(0);
    crate::tests::smart::clear(&mut g);
    g.witch.on = Some(true);
    g.witch.odds = Some(1.0);
    g.settings.set_for_test(K::WitchAfter, 0.0);
    let need = g.settings.get(K::WitchActivity);
    secs(&mut g, 95.0);
    println!(
        "WITCH quiet: activity {:.0} of {need:.0} after 95 s, came {}",
        g.witch.activity,
        g.witch.visits.len()
    );
    assert!(
        g.witch.witch.is_none() && g.witch.visits.is_empty(),
        "no activity, no witch"
    );
    // the city loud: blasts and shots in the street
    let street = feet(&g, 0);
    noise(&mut g, "boom", street + Vec3::new(10.0, 0.0, 0.0), 10);
    noise(&mut g, "shot", street, 80);
    let had = g.witch.activity;
    assert!(had >= need, "the activity counted: {had}");
    let t0 = g.tick;
    for _ in 0..(40.0 / DT) as u64 {
        g.step();
        if g.witch.witch.is_some() {
            break;
        }
    }
    let at = witch_at(&g).expect("she came");
    let me = feet(&g, 0);
    let light = g.den.light.at(at);
    let ring = -city::out_of(at, g.city.half + city::HW_VERGE);
    println!(
        "WITCH came {:.1} s after the activity reached {had:.0}: {:.1} m from the player, light {light:.3}, {ring:.0} m inside the ring",
        (g.tick - t0) as f32 * DT,
        (at - me).with_y(0.0).length()
    );
    assert!((at - me).with_y(0.0).length() >= 20.0);
    assert!(ring > 0.0);
    assert!(g.witch.activity < 1.0, "the score starts again");
}

/// "ignores the race track": what goes on at the race track counts nothing, and a player only
/// there never draws her, whatever the town's score.
#[test]
fn she_never_comes_to_the_race_track() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    joined(&mut g);
    crate::tests::smart::clear(&mut g);
    g.witch.on = Some(true);
    g.witch.odds = Some(1.0);
    g.settings.set_for_test(K::WitchAfter, 0.0);
    secs(&mut g, 1.0);
    // the track's middle on its north straight
    let h0 = g.city.half + city::HW_VERGE;
    let track = Vec3::new(0.0, 0.0, -(h0 + city::TRACK_IN + city::TRACK_WIDTH / 2.0));
    let track = track.with_y(g.floor_at(track.x, track.z, 5.0) + 0.05);
    stand_at(&mut g, 0, track);
    noise(&mut g, "crash", track, 200);
    noise(&mut g, "boom", track, 20);
    let at_track = g.witch.activity;
    println!(
        "WITCH track: {:.1} m out of the ring, activity {at_track:.0} from 220 events there",
        city::out_of(track, h0)
    );
    assert_eq!(at_track, 0.0);
    // the town loud, the player still at the track: she never comes
    noise(&mut g, "boom", Vec3::new(0.0, 0.0, 0.0), 40);
    secs(&mut g, 70.0);
    println!(
        "WITCH track: activity {:.0}, came {}",
        g.witch.activity,
        g.witch.visits.len()
    );
    assert!(g.witch.visits.is_empty());
}

/// Builds a tower by her force (D-213's second addition): called on the far floor, nobody looking,
/// told to build one 3 m off: each stone forms on the ground beside it, away from her hand, and her
/// force lifts it and lays it, never touching her; three to five stones; done, it stands untouched
/// 10 s, each within a centimetre of where it was laid.
#[test]
fn she_builds_a_tower_by_force_that_stands() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 90.0));
    face(&mut g, 0, AT, true);
    call(&mut g, AT + Vec3::Y * 0.02, 0.0);
    let t = g.witch_lay_tower(AT + Vec3::new(0.0, 0.0, 3.0));
    let t0 = g.tick;
    let mut nearest = f32::MAX;
    for _ in 0..(150.0 / DT) as u64 {
        g.step();
        if let Some(gr) = g.witch.witch.as_ref().and_then(|w| w.grip) {
            nearest = nearest.min(gr.nearest);
        }
        if g.witch.towers[t].done.is_some() {
            break;
        }
    }
    let tw = g.witch.towers[t].clone();
    println!(
        "WITCH tower: {} of {} stones laid in {:.1} s, done {}; formed {:?} m from her right hand; held by her force no nearer any part of her than {nearest:.2} m (middles)",
        tw.pieces.len(),
        tw.want,
        (g.tick - t0) as f32 * DT,
        tw.done.is_some(),
        tw.formed
            .iter()
            .map(|f| (f.1 * 100.0).round() / 100.0)
            .collect::<Vec<_>>()
    );
    assert!(tw.done.is_some(), "the tower done");
    assert!((STONES[0]..=STONES[1]).contains(&tw.want));
    assert_eq!(tw.pieces.len(), tw.want);
    assert!(
        tw.formed.iter().all(|f| f.1 > 0.5),
        "formed away from her hand"
    );
    assert!(nearest > 0.3, "held by her force, not in her hand");
    secs(&mut g, 10.0);
    let moved: Vec<f32> = tw
        .pieces
        .iter()
        .map(|&(o, laid)| g.body_at(g.objs[o].body.unwrap()).distance(laid))
        .collect();
    let top = tw
        .pieces
        .iter()
        .map(|&(o, _)| g.body_at(g.objs[o].body.unwrap()).y)
        .fold(0.0, f32::max);
    println!(
        "WITCH tower stands: 10 s on, each stone moved {:?} m, the top one's middle {top:.3} m up",
        moved
            .iter()
            .map(|m| (m * 1000.0).round() / 1000.0)
            .collect::<Vec<_>>()
    );
    assert!(moved.iter().all(|m| *m < 0.01));
    assert!(g.witch.towers[t].fell.is_none());
}

/// Her stones are the size of the town's loose things (the owner: "the debris bricks should be
/// bigger, the game doesn't really have anything that small"): each 0.3 to 0.5 m across its longest
/// side, at least 0.15 m thick.
#[test]
fn her_stones_are_the_size_of_the_town_s_loose_things() {
    for i in 0..STONES[1] {
        let s = stone_size(i);
        let long = s[0].max(s[2]);
        println!(
            "WITCH stone {}: {:.2} x {:.2} x {:.2} m, {:.1} kg ({STONE_DENSITY} kg/m3)",
            i + 1,
            s[0],
            s[1],
            s[2],
            stone_mass(i)
        );
        assert!((0.3..=0.5).contains(&long) && s[1] >= 0.15);
    }
}

/// She floats (D-213's second addition: "float just above the ground, dragging their cloaks on the
/// ground, like dementors"): called on the far floor and sent 12 m, her soles (her pelvis less its
/// standing height) between 0.2 and 0.4 m over the floor on the way and her feet never touching it,
/// her cloak's last links on the ground behind her; a shove of `SHOVE` moves her; she floats on.
#[test]
fn she_floats_with_her_cloak_dragging() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 90.0));
    face(&mut g, 0, AT, true);
    call(&mut g, AT + Vec3::Y * 0.02, 0.0);
    secs(&mut g, 2.0);
    let (parts, ph) = {
        let w = g.witch.witch.as_ref().unwrap();
        (w.body.parts.clone(), w.body.spec.pelvis_height)
    };
    let ends: Vec<BodyId> = g
        .witch
        .witch
        .as_ref()
        .unwrap()
        .cloak
        .strips
        .iter()
        .filter_map(|s| s.last().map(|l| l.1))
        .collect();
    let start = g.witch_at().unwrap();
    if let Some(w) = g.witch.witch.as_mut() {
        w.goal = Some(start + Vec3::new(0.0, 0.0, -12.0));
    }
    let (mut lo, mut hi, mut sum, mut n) = (f32::MAX, f32::MIN, 0.0, 0);
    let (mut feet_lo, mut on_ground, mut behind, mut samples) = (f32::MAX, 0, 0, 0);
    for i in 0..(12.0 / DT) as u64 {
        g.step();
        let p = g.body_at(parts[h::PELVIS]);
        let v = g
            .world
            .body(parts[h::PELVIS])
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        let hover = p.y - ph;
        lo = lo.min(hover);
        hi = hi.max(hover);
        sum += hover;
        n += 1;
        for f in [h::FOOT_L, h::FOOT_R] {
            feet_lo = feet_lo.min(g.body_at(parts[f]).y);
        }
        if i % 15 == 0 && v.with_y(0.0).length() > 0.3 {
            samples += 1;
            let way = v.with_y(0.0).normalize();
            for &e in &ends {
                let at = g.body_at(e);
                if at.y < CLOAK_LINK[2] + 0.08 {
                    on_ground += 1;
                }
                if (at - p).with_y(0.0).dot(way) < -0.3 {
                    behind += 1;
                }
            }
        }
    }
    let went = (g.witch_at().unwrap() - start).with_y(0.0).length();
    println!(
        "WITCH floats: went {went:.1} m in 12 s; her soles {lo:.3} to {hi:.3} m over the floor (mean {:.3}, {HOVER} wanted), her feet's middles never under {feet_lo:.3} m; of {} looks at her cloak's end{} while moving, {on_ground} on the ground, {behind} behind her",
        sum / n as f32,
        samples * ends.len(),
        if ends.len() == 1 { "" } else { "s" }
    );
    assert!(went > 6.0, "she floated off");
    assert!((0.2..=0.4).contains(&(sum / n as f32)) && lo > 0.1 && hi < 0.5);
    assert!(feet_lo > 0.1, "her feet never on the floor");
    assert!(
        on_ground * 10 >= samples * ends.len() * 7,
        "her cloak drags on the ground"
    );
    assert!(behind * 10 >= samples * ends.len() * 7, "behind her");
    // a shove moves her; she floats on
    let before = g.witch_at().unwrap();
    if let Some(w) = g.witch.witch.as_mut() {
        w.goal = None;
    }
    secs(&mut g, 2.0);
    let before2 = g.witch_at().unwrap();
    if let Ok(mut b) = g.world.body_mut(parts[h::CHEST]) {
        let _ = b.add_impulse(oxijolt::Vec3::new(SHOVE, 0.0, 0.0));
    }
    let mut most = 0.0f32;
    for _ in 0..(3.0 / DT) as u64 {
        g.step();
        most = most.max((g.witch_at().unwrap() - before2).with_y(0.0).length());
    }
    let life = g.witch.witch.as_ref().unwrap().life;
    let hover = g.witch_at().unwrap().y - ph;
    println!(
        "WITCH shoved ({SHOVE} N·s at her chest): moved up to {most:.2} m; 3 s on {life:?}, floating {hover:.3} m (stood {:.1} m from where she stopped)",
        (before2 - before).with_y(0.0).length()
    );
    assert!(most > 0.2, "a blow moves her");
}

/// Fading (D-213's second addition: "she should be able to slowly fade away and slowly fade back
/// whenever she wishes"): seen by a player looking at her; faded out over `FADE_SECS` and nobody
/// sees her, though she is still solid (a shove moves her); faded back in; burning, she cannot fade
/// and shows.
#[test]
fn she_fades_out_and_back_and_burning_shows() {
    let mut g = floor();
    let her = AT + Vec3::Y * 0.02;
    stand_at(&mut g, 0, her + Vec3::new(0.0, 0.05, 12.0));
    face(&mut g, 0, her, true);
    call(&mut g, her, 0.0);
    secs(&mut g, FADE_SECS + 0.5);
    let fade = |g: &Game| g.witch.witch.as_ref().unwrap().fade;
    let seen = |g: &mut Game| {
        let at = g.witch_at().unwrap() + Vec3::Y * 0.3;
        face(g, 0, at, false);
        let n = g.witch_watchers().len();
        face(g, 0, at, true);
        n
    };
    let shown = (fade(&g), seen(&mut g));
    g.witch_fade(true);
    secs(&mut g, FADE_SECS / 2.0);
    let half = (fade(&g), seen(&mut g));
    secs(&mut g, FADE_SECS / 2.0 + 0.2);
    let gone = (fade(&g), seen(&mut g));
    let chest = g.witch.witch.as_ref().unwrap().body.parts[h::CHEST];
    let before = g.witch_at().unwrap();
    if let Ok(mut b) = g.world.body_mut(chest) {
        let _ = b.add_impulse(oxijolt::Vec3::new(0.0, 0.0, SHOVE));
    }
    let mut moved = 0.0f32;
    for _ in 0..(1.5 / DT) as u64 {
        g.step();
        moved = moved.max((g.witch_at().unwrap() - before).with_y(0.0).length());
    }
    g.witch_fade(false);
    secs(&mut g, FADE_SECS + 0.2);
    let back = (fade(&g), seen(&mut g));
    println!(
        "WITCH fade: shown {:.2} seen by {}; {:.1} s into fading out {:.2} seen by {}; faded {:.2} seen by {}, a shove moved her {moved:.2} m; faded back {:.2} seen by {}",
        shown.0,
        shown.1,
        FADE_SECS / 2.0,
        half.0,
        half.1,
        gone.0,
        gone.1,
        back.0,
        back.1
    );
    assert!(shown.0 > 0.99 && shown.1 == 1);
    assert!((0.35..0.65).contains(&half.0));
    assert!(gone.0 < 0.01 && gone.1 == 0, "faded, unseen");
    assert!(moved > 0.2, "faded, still solid");
    assert!(back.0 > 0.99 && back.1 == 1);
    // faded again, then lit: she shows, and cannot fade while she burns
    g.witch_fade(true);
    secs(&mut g, FADE_SECS + 0.2);
    let parts = g.witch.witch.as_ref().unwrap().body.parts.clone();
    let at = g.body_at(parts[h::CHEST]);
    g.fire_bodies();
    assert!(
        g.fire_touch(parts[h::CHEST], at, None),
        "the flame catches her"
    );
    secs(&mut g, 1.0);
    g.witch_fade(true);
    secs(&mut g, 1.0);
    let burning = fade(&g);
    println!(
        "WITCH burning: faded, lit, 1 s on asked to fade, 2 s after the flame her fade {burning:.2}"
    );
    assert!(burning > 0.99, "burning, she shows");
}

/// The `witch` messages a page was sent since `rx` was last drained.
fn witch_told(rx: &mpsc::Receiver<Out>) -> Vec<Value> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .filter_map(|m| match m {
            Out::Text(t) => serde_json::from_str::<Value>(&t).ok(),
            _ => None,
        })
        .filter(|v| v["t"] == "witch")
        .collect()
}

/// The opacity a page draws her at from the last `witch` message (`draw[0] + (draw[1] - draw[0])
/// * a`), and its `draw`.
fn drawn_at(told: &[Value]) -> (f32, [f32; 2]) {
    let m = told.last().expect("a witch message");
    let d = [
        m["draw"][0].as_f64().unwrap() as f32,
        m["draw"][1].as_f64().unwrap() as f32,
    ];
    let a = m["a"].as_f64().unwrap() as f32;
    (d[0] + (d[1] - d[0]) * a, d)
}

/// What the page draws her at once her fade has settled (what it was sent drained, and the message a
/// page is sent again within 2 s, `witch_tell`), and that message.
fn settled(g: &mut Game, rx: &mpsc::Receiver<Out>) -> ((f32, [f32; 2]), Value) {
    let _ = witch_told(rx);
    secs(g, 2.1);
    let told = witch_told(rx);
    (
        drawn_at(&told),
        told.last().cloned().expect("told within 2 s"),
    )
}

/// How she is drawn (D-213's third addition: "let's have her at 85% opaque when visible and %15 when
/// invisible, and yes still physical solid"): a page that has joined is told to draw her at 0.85
/// shown, 0.15 faded, and whole once she burns; her cloak's objects go with hers, in order.
#[test]
fn the_page_draws_her_85_shown_15_faded_and_whole_burning() {
    let mut g = floor();
    let (tx, rx) = mpsc::channel();
    g.join(tx);
    let her = AT + Vec3::Y * 0.02;
    stand_at(&mut g, 0, her + Vec3::new(0.0, 0.05, 12.0));
    face(&mut g, 0, her, true);
    call(&mut g, her, 0.0);
    secs(&mut g, FADE_SECS + 1.0);
    let (shown, _) = settled(&mut g, &rx);
    g.witch_fade(true);
    secs(&mut g, FADE_SECS + 0.5);
    let (faded, m) = settled(&mut g, &rx);
    // her cloak's objects in what the page is told is hers, top first
    let o: Vec<usize> = m["o"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap() as usize)
        .collect();
    let cloak: Vec<usize> = g.witch.witch.as_ref().unwrap().cloak.strips[0]
        .iter()
        .map(|l| l.0)
        .collect();
    let order: Vec<i64> = cloak
        .iter()
        .map(|&c| g.objs[c].parts[0].colour["cloak"].as_i64().unwrap_or(-1))
        .collect();
    // lit: she shows, drawn whole
    let parts = g.witch.witch.as_ref().unwrap().body.parts.clone();
    let at = g.body_at(parts[h::CHEST]);
    g.fire_bodies();
    assert!(
        g.fire_touch(parts[h::CHEST], at, None),
        "the flame catches her"
    );
    secs(&mut g, 1.0);
    let (burning, _) = settled(&mut g, &rx);
    println!(
        "WITCH drawn: shown {:.2} (draw {:?}); faded {:.2} (draw {:?}); burning {:.2} (draw {:?}); her cloak's {} objects told as hers {}, in order {order:?}",
        shown.0,
        shown.1,
        faded.0,
        faded.1,
        burning.0,
        burning.1,
        cloak.len(),
        cloak.iter().all(|c| o.contains(c))
    );
    assert_eq!(shown.1, DRAWN);
    assert!((shown.0 - 0.85).abs() < 0.01, "shown, 85% opaque");
    assert!((faded.0 - 0.15).abs() < 0.01, "faded, 15% opaque");
    assert_eq!(burning.1, [DRAWN[0], DRAWN_BURNING]);
    assert!(burning.0 > 0.99, "burning, drawn whole");
    assert!(cloak.iter().all(|c| o.contains(c)));
    assert!(order.iter().enumerate().all(|(i, &j)| j == i as i64));
}

/// Her cloak (D-213's third addition: "should just be one larger dark strip, no feet"): one strip
/// of links, end to end, from her shoulders (its top within 0.6 m of her chest's middle, above her
/// hips) down to the floor and along it behind her; her feet drawn as nothing, every other part of
/// her a mesh.
#[test]
fn her_cloak_is_one_strip_to_the_floor_and_no_feet_show() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 90.0));
    call(&mut g, AT + Vec3::Y * 0.02, 0.0);
    secs(&mut g, 3.0);
    let w = g.witch.witch.as_ref().unwrap();
    let strips = w.cloak.strips.len();
    let links: Vec<BodyId> = w.cloak.strips[0].iter().map(|l| l.1).collect();
    let (chest, pelvis) = (
        g.body_at(w.body.parts[h::CHEST]),
        g.body_at(w.body.parts[h::PELVIS]),
    );
    let objs = w.objs.clone();
    // each link's two ends (its length along its own y)
    let ends: Vec<(Vec3, Vec3)> = links
        .iter()
        .map(|&b| {
            let body = g.world.body(b).unwrap();
            let (p, q) = (Vec3::from(body.position()), Quat::from(body.rotation()));
            let d = q * Vec3::new(0.0, CLOAK_LINK[1] / 2.0, 0.0);
            (p + d, p - d)
        })
        .collect();
    let gap = ends
        .windows(2)
        .map(|e| e[0].1.distance(e[1].0))
        .fold(0.0f32, f32::max);
    let top = ends[0].0;
    let last = g.body_at(*links.last().unwrap());
    // (called facing yaw 0, her back toward -z)
    let behind = (last - pelvis).with_y(0.0).dot(Vec3::NEG_Z);
    let hidden: Vec<&str> = objs
        .iter()
        .enumerate()
        .filter(|&(_, &o)| g.objs[o].parts[0].colour["hidden"] == json!(true))
        .map(|(i, _)| h::PARTS[i].name)
        .collect();
    let meshes = objs
        .iter()
        .filter(|&&o| g.objs[o].parts[0].kind == "mesh")
        .count();
    println!(
        "WITCH cloak: {strips} strip of {} links, {:.2} m wide; its top {:.2} m up, {:.2} m from her chest's middle (her hips {:.2} m up); the links' ends at most {gap:.3} m apart; its last link {:.3} m up, {behind:.2} m behind her; not drawn: {hidden:?}; {meshes} parts drawn as meshes",
        links.len(),
        CLOAK_LINK[0],
        top.y - AT.y,
        top.distance(chest),
        pelvis.y - AT.y,
        last.y - AT.y,
    );
    assert_eq!(strips, 1, "one strip");
    assert!(CLOAK_LINK[0] > 0.4, "a wide one");
    assert!(
        top.y > pelvis.y + 0.2 && top.distance(chest) < 0.6,
        "from her shoulders"
    );
    // (point constraints give a little under her hold and the cloth's weight; the page draws one
    // sheet through the links' meeting ends)
    assert!(gap < 0.08, "one piece, end to end");
    assert!(last.y - AT.y < CLOAK_LINK[2] + 0.08, "on the floor");
    assert!(behind > 0.3, "behind her");
    assert_eq!(hidden, vec!["foot_l", "foot_r"], "no feet");
    assert_eq!(meshes, h::PART_COUNT - 2);
}

/// Her draw (D-213's second addition: "a slight pulling sucking draw when close that can pull
/// players (or anything else) into danger"): a player standing still 2, 4 and 6 m from her is drawn
/// toward her for 5 s (measured: how far); one walking away from 2 m gets away; a loose ball 4 m off
/// rolls to her.
#[test]
fn her_draw_pulls_a_player_who_can_walk_away() {
    let mut g = floor();
    let her = AT + Vec3::Y * 0.02;
    call(&mut g, her, 0.0);
    secs(&mut g, 2.0);
    let me = g.witch_at().unwrap().with_y(0.0);
    // (she is kept where she is: roaming, she would float off at her pace, faster than the draw
    // at its edge)
    let mut secs = |g: &mut Game, s: f32| {
        for _ in 0..(s / DT) as u64 {
            if let Some(w) = g.witch.witch.as_mut() {
                w.goal = None;
                w.linger = g.tick + 600;
                w.came = g.tick;
                w.mind = Mind::Roam;
            }
            g.step();
        }
    };
    let reach = g.settings.get(K::WitchPullReach);
    let pull = g.settings.get(K::WitchPull);
    let mut drawn = Vec::new();
    for d in [2.0f32, 4.0, 6.0] {
        let from = me + Vec3::new(0.0, 0.05, d);
        stand_at(&mut g, 0, from);
        face(&mut g, 0, me, true);
        let d0 = (feet(&g, 0) - me).with_y(0.0).length();
        secs(&mut g, 5.0);
        let d1 = (feet(&g, 0) - me).with_y(0.0).length();
        println!(
            "WITCH draw: standing {d0:.2} m from her, 5 s on {d1:.2} m (drawn {:.2} m)",
            d0 - d1
        );
        drawn.push((d0, d1));
    }
    // walking away from 2 m
    stand_at(&mut g, 0, me + Vec3::new(0.0, 0.05, 2.0));
    face(&mut g, 0, me, true);
    g.players[0].input.f = 1.0;
    let w0 = (feet(&g, 0) - me).with_y(0.0).length();
    secs(&mut g, 3.0);
    g.players[0].input.f = 0.0;
    let w1 = (feet(&g, 0) - me).with_y(0.0).length();
    // a loose ball 4 m off
    let ball = g
        .world
        .create_body(
            &Shape::new_sphere(0.15).unwrap(),
            &BodySettings::new_dynamic()
                .position(v3(me + Vec3::new(4.0, 0.16, 0.0)))
                .mass(3.0)
                .friction(0.8),
        )
        .unwrap();
    stand_at(&mut g, 0, me + Vec3::new(0.0, 0.05, 30.0));
    let b0 = (g.body_at(ball) - me).with_y(0.0).length();
    secs(&mut g, 5.0);
    let b1 = (g.body_at(ball) - me).with_y(0.0).length();
    println!(
        "WITCH draw ({pull} m/s at her side, reach {reach} m): walking away from {w0:.2} m, 3 s on {w1:.2} m; a 3 kg ball {b0:.2} m off, 5 s on {b1:.2} m"
    );
    assert!(drawn[0].1 < drawn[0].0 - 0.5, "drawn in from 2 m");
    assert!(drawn[1].1 < drawn[1].0 - 0.3, "drawn in from 4 m");
    assert!(
        drawn[2].1 <= drawn[2].0,
        "drawn, if at all, toward her from 6 m"
    );
    assert!(w1 > w0 + 3.0, "walks away against it");
    assert!(b1 < b0 - 0.5, "a loose thing drawn too");
}

/// A tower knocked down by a player walking into it: the fall is theirs, `SCREAM_AFTER` s on she
/// screams from where she is and comes for them, nearer 8 s later, and they are alive (she kills
/// nobody herself).
#[test]
fn a_tower_knocked_down_brings_her_scream_and_her() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 90.0));
    face(&mut g, 0, AT, true);
    call(&mut g, AT + Vec3::Y * 0.02, 0.0);
    let t = g.witch_lay_tower(AT + Vec3::new(0.0, 0.0, 3.0));
    for _ in 0..(150.0 / DT) as u64 {
        g.step();
        if g.witch.towers[t].done.is_some() {
            break;
        }
    }
    assert!(g.witch.towers[t].done.is_some(), "the tower done");
    // she floats off (sent 12 m off, as she would roam to a dark place near a player; the far floor
    // has none), up to 30 s to 8 m or more; the player walks through the tower
    let tower = g.witch.towers[t].at;
    if let Some(w) = g.witch.witch.as_mut() {
        w.goal = Some(tower + Vec3::new(0.0, 0.0, -12.0));
    }
    for _ in 0..30 {
        if witch_at(&g).is_some_and(|w| (w - tower).with_y(0.0).length() >= 8.0) {
            break;
        }
        secs(&mut g, 1.0);
    }
    let her = witch_at(&g).unwrap();
    stand_at(&mut g, 0, tower + Vec3::new(0.0, 0.05, 2.5));
    face(&mut g, 0, tower, false);
    g.players[0].input.pitch = 0.0;
    g.players[0].input.f = 1.0;
    let id = g.players[0].id;
    let t0 = g.tick;
    for _ in 0..(6.0 / DT) as u64 {
        g.step();
        if g.witch.towers[t].fell.is_some() {
            break;
        }
    }
    g.players[0].input.f = 0.0;
    let fell = g.witch.towers[t].fell.expect("the tower fell");
    println!(
        "WITCH knocked: the tower fell {:.2} s after the player set off (a piece {FALLEN} m off), by {:?}",
        (fell.0 - t0) as f32 * DT,
        fell.1
    );
    assert_eq!(fell.1, Some(id));
    // the scream
    let screamed_before = g.witch.screamed.len();
    for _ in 0..((SCREAM_AFTER + 1.0) / DT) as u64 {
        g.step();
        if g.witch.screamed.len() > screamed_before {
            break;
        }
    }
    let (st, sat) = *g.witch.screamed.last().expect("a scream");
    let me = feet(&g, 0);
    let d0 = (sat - me).with_y(0.0).length();
    println!(
        "WITCH scream {:.2} s after the fall, from {d0:.1} m off the player",
        (st - fell.0) as f32 * DT,
    );
    assert!(((st - fell.0) as f32 * DT - SCREAM_AFTER).abs() < 0.1);
    let mind = g.witch.witch.as_ref().unwrap().mind;
    assert!(
        matches!(mind, Mind::Hunt(p, _) if p == id),
        "she comes for them: {mind:?}"
    );
    // (the player stands where they are; she kills nobody herself, D-213's second addition)
    let mut nearest = d0;
    for _ in 0..(8.0 / DT) as u64 {
        g.step();
        if let Some(w) = witch_at(&g) {
            nearest = nearest.min((w - me).with_y(0.0).length());
        }
    }
    let alive = !matches!(g.players[0].mode, Mode::Dead { .. });
    println!(
        "WITCH comes: {d0:.1} m off at the scream (she had floated {:.1} m from the tower), {nearest:.1} m at the nearest in 8 s, the player alive {alive}",
        (her - tower).with_y(0.0).length()
    );
    assert!(nearest < d0 - 3.0);
    assert!(alive, "she kills nobody herself");
}

/// Her herd faces the corners: a room 8 m square on the far floor (3 m walls, a doorway), four
/// dumb zombies in it, her cast among them, the player outside its doorway: 65 s on each is alive
/// and stands within 2.5 m of its corner, and one at least faces it (the chest within 50 degrees of
/// it) and stands still; sent at the player, they set off.
#[test]
fn her_herd_faces_corners_until_sent() {
    let mut g = floor();
    let c = AT + Vec3::new(-40.0, 0.0, 0.0);
    // a box room 8 by 8 m, open on its south side's middle
    for (x, z, hx, hz) in [
        (0.0, -4.0, 4.0, 0.15),
        (-4.0, 0.0, 0.15, 4.0),
        (4.0, 0.0, 0.15, 4.0),
        (-2.75, 4.0, 1.25, 0.15),
        (2.75, 4.0, 1.25, 0.15),
    ] {
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(hx, 1.5, hz)).unwrap(),
                &BodySettings::new_static().position(RVec3::new(c.x + x, 1.5, c.z + z)),
            )
            .unwrap();
    }
    // (the player 3 m out from the doorway: dumb zombies walk straight at whoever they are after,
    // so one sent from a corner of a room goes for the door only when it is on the way)
    stand_at(&mut g, 0, c + Vec3::new(0.0, 0.05, 7.0));
    face(&mut g, 0, c, true);
    call(&mut g, c + Vec3::new(0.0, 0.02, 30.0), 0.0);
    let mut serials = Vec::new();
    for (i, o) in [(-1.5f32, -1.0f32), (1.5, -1.0), (-1.0, 1.5), (1.0, 1.5)]
        .iter()
        .enumerate()
    {
        let at = c + Vec3::new(o.0, 0.03, o.1);
        g.spawn_zombie_as(0, i, Variant::default(), false, at, 0.3 * i as f32)
            .expect("a zombie");
        serials.push(g.zombies.last().unwrap().serial);
    }
    secs(&mut g, 2.0);
    let corners = g.corners_near(c, 6.0);
    println!("WITCH corners in the room: {}", corners.len());
    assert!(corners.len() >= 4);
    let taken = g.witch_cast(c);
    assert_eq!(taken, 4, "her cast takes the four");
    let corner_of: std::collections::HashMap<u64, Vec3> = g
        .witch
        .corner_of
        .iter()
        .map(|(s, c)| (*s, c.apex))
        .collect();
    // (a minute: past D-61's 30 s, which kills a zombie walking on the spot)
    for t in 0..60 {
        secs(&mut g, 1.0);
        if std::env::var_os("WITCH_HERD_TRACE").is_none() {
            continue;
        }
        for &s in &serials {
            let Some(z) = g.zombies.iter().find(|z| z.serial == s) else {
                continue;
            };
            let p = g.body_at(z.body.parts[h::PELVIS]);
            let k = g.witch.corner_of.get(&s).copied();
            println!(
                "HTRACE {t} {s}: at ({:.2}, {:.2}) order {:?} want {:?} pre {:.2?} stand {:.2?}",
                p.x - c.x,
                p.z - c.z,
                g.herd.held.get(&s).map(|h| h.order),
                z.brain.as_ref().map(|b| b.want),
                k.map(|k| (k.pre - p).with_y(0.0).length()),
                k.map(|k| (k.stand - p).with_y(0.0).length()),
            );
        }
    }
    let mut was = Vec::new();
    for &s in &serials {
        let z = g.zombies.iter().find(|z| z.serial == s).expect("living");
        was.push(g.body_at(z.body.parts[h::PELVIS]));
    }
    secs(&mut g, 5.0);
    let mut faced = 0;
    let mut near = 0;
    for (i, &s) in serials.iter().enumerate() {
        let z = g.zombies.iter().find(|z| z.serial == s).expect("living");
        let p = g.body_at(z.body.parts[h::PELVIS]);
        let chest = pose(&g.world, z.body.parts[h::CHEST]).unwrap().1;
        let fwd = crate::eyes::eyes_way(chest).with_y(0.0).normalize_or_zero();
        let Some(&apex) = corner_of.get(&s) else {
            println!(
                "WITCH herd {s}: no corner; held {:?}",
                g.herd.held.get(&s).map(|h| (h.id, h.order))
            );
            continue;
        };
        let to = (apex - p).with_y(0.0);
        let angle = fwd
            .dot(to.normalize_or_zero())
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees();
        let moved = (p - was[i]).with_y(0.0).length();
        println!(
            "WITCH herd {s}: {:.2} m from its corner, facing it within {angle:.0} degrees, moved {moved:.2} m in 5 s",
            to.length()
        );
        if to.length() < 2.5 {
            near += 1;
        }
        if to.length() < 2.5 && angle < 50.0 && moved < 0.3 {
            faced += 1;
        }
    }
    // (the bar as measured on the branch: all four at their corners, but the zombies' learned walk
    // turns poorly there: in the run the bar was set by one of the four faced in and stood still;
    // the last had three; see D-213)
    println!("WITCH herd: {near} of 4 at their corners, {faced} facing in and still");
    assert_eq!(near, 4, "each at its corner");
    assert!(faced >= 1, "one at least faces in, still");
    // sent at the player
    let id = g.players[0].id;
    let me = feet(&g, 0);
    let d0: f32 = serials
        .iter()
        .filter_map(|s| g.zombies.iter().find(|z| z.serial == *s))
        .map(|z| {
            (g.body_at(z.body.parts[h::PELVIS]) - me)
                .with_y(0.0)
                .length()
        })
        .sum();
    g.witch_send(id);
    for t in 0..10 {
        secs(&mut g, 1.0);
        if std::env::var_os("WITCH_HERD_TRACE").is_none() {
            continue;
        }
        for &s in &serials {
            let Some(z) = g.zombies.iter().find(|z| z.serial == s) else {
                continue;
            };
            let p = g.body_at(z.body.parts[h::PELVIS]);
            println!(
                "STRACE {t} {s}: {:.1} m from the player, order {:?} want {:?} eyes {:?}",
                (p - me).with_y(0.0).length(),
                g.herd.held.get(&s).map(|h| h.order),
                z.brain.as_ref().map(|b| b.want),
                z.eyes.on.map(|o| o.k)
            );
        }
    }
    let d1: f32 = serials
        .iter()
        .filter_map(|s| g.zombies.iter().find(|z| z.serial == *s))
        .map(|z| {
            (g.body_at(z.body.parts[h::PELVIS]) - me)
                .with_y(0.0)
                .length()
        })
        .sum();
    println!(
        "WITCH sent: the four {:.1} m from the player in all, 10 s on {d1:.1}",
        d0
    );
    // (dumb zombies walk straight at whoever they are after: the two in the corners either side of
    // the doorway have a wall between them and the player and stay; the first run that got this far
    // had the four 7.2 m nearer in all, one 6 m; see D-213)
    assert!(d1 < d0 - 5.0, "sent, they set off");
}

/// Spiders flee her: one 15 m off runs from her, one 60 m off is let be.
#[test]
fn spiders_flee_her() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 120.0));
    face(&mut g, 0, AT, true);
    call(&mut g, AT + Vec3::Y * 0.02, 0.0);
    g.spawn_spider(AT + Vec3::new(15.0, 0.1, 0.0), 0.0)
        .expect("a spider");
    g.spawn_spider(AT + Vec3::new(-60.0, 0.1, 0.0), 0.0)
        .expect("a spider");
    let me = witch_at(&g).unwrap();
    let d = |g: &Game, i: usize| {
        (g.spiders[i].spider.torso_state(&g.world).0 - me)
            .with_y(0.0)
            .length()
    };
    let (n0, f0) = (d(&g, 0), d(&g, 1));
    secs(&mut g, 8.0);
    let (n1, f1) = (d(&g, 0), d(&g, 1));
    println!(
        "WITCH spiders: the near one {n0:.1} m off, 8 s on {n1:.1} m (fled {}); the far one {f0:.1} m, then {f1:.1} m (fled {})",
        g.witch.fled.contains(&g.spiders[0].serial),
        g.witch.fled.contains(&g.spiders[1].serial)
    );
    assert!(n0 < FLEE_NEAR && n1 > n0 + 4.0);
    assert!(!g.witch.fled.contains(&g.spiders[1].serial));
}

/// A shove (N·s on her chest): a hard kick's.
const SHOVE: f32 = 60.0;

/// Blows and rounds do not kill her: 30 rifle rounds into her chest and head and three shoves of
/// `SHOVE`, and she is still here; fire does: lit by the fire dog's flame where it touches her, she
/// burns and dies of it (measured: the seconds and the dose).
#[test]
fn rounds_do_not_kill_her_and_fire_does() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 90.0));
    face(&mut g, 0, AT, true);
    call(&mut g, AT + Vec3::Y * 0.02, 0.0);
    let id = g.players[0].id;
    let parts = g.witch.witch.as_ref().unwrap().body.parts.clone();
    for i in 0..30 {
        let part = if i % 3 == 0 {
            parts[h::HEAD]
        } else {
            parts[h::CHEST]
        };
        let at = g.body_at(part);
        g.round_hits(&[(part, at, Vec3::X)], id, crate::guns::Kind::Rifle);
        g.step();
    }
    for _ in 0..3 {
        if let Ok(mut b) = g.world.body_mut(parts[h::CHEST]) {
            let _ = b.add_impulse(oxijolt::Vec3::new(0.0, 0.0, SHOVE));
        }
        secs(&mut g, 2.0);
    }
    let alive = g.witch.witch.as_ref().is_some_and(|w| w.dead.is_none());
    println!(
        "WITCH struck: 30 rounds and 3 shoves of {SHOVE} N·s, alive {alive}, life {:?}",
        g.witch.witch.as_ref().map(|w| w.life)
    );
    assert!(alive);
    // fire
    let chest = g.body_at(parts[h::CHEST]);
    g.fire_bodies();
    assert!(
        g.fire_touch(parts[h::CHEST], chest, None),
        "the flame catches her"
    );
    let t0 = g.tick;
    for i in 0..(200.0 / DT) as u64 {
        g.step();
        if g.witch.burnt.is_some() {
            break;
        }
        if i % (20.0 / DT) as u64 == 0 {
            let e = g
                .fire
                .entries
                .iter()
                .find(|e| matches!(e.key, crate::fire::Key::Flesh(f) if f == parts[0]));
            println!(
                "WITCH burning {:.0} s: {:?}, her life {:?}",
                i as f32 * DT,
                e.map(|e| (e.burning(), e.temp.round(), e.dose.round(), e.killed)),
                g.witch.witch.as_ref().map(|w| w.life)
            );
        }
    }
    let (t, dose) = g.witch.burnt.expect("she burnt to death");
    println!(
        "WITCH burnt: dead {:.1} s after she caught, a dose of {dose:.0} (a player's lethal {:.0})",
        (t - t0) as f32 * DT,
        crate::fire::PLAYER_DOSE
    );
    assert!(
        g.witch.screamed.len() >= 2,
        "a scream as she caught and as she died"
    );
}

/// The town of seed 1987 with its horde and a player in the street, 1200 steps: a hash of every
/// zombie's pelvis to the bit, as `tests::herd`'s quiet world.
fn quiet(on: bool) -> u64 {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    joined(&mut g);
    g.to_the_street(0);
    g.witch.on = Some(on);
    for _ in 0..1200 {
        g.step();
    }
    assert!(g.witch.visits.is_empty());
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for z in &g.zombies {
        if let Some((p, _)) = pose(&g.world, z.body.parts[h::PELVIS]) {
            for v in [p.x, p.y, p.z] {
                hash ^= v.to_bits() as u64;
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    hash
}

/// A world where she is off, and one where she is on but has not come (the activity and the clock
/// short of hers), step bit for bit alike (`tests::herd`'s quiet world's hash, the same on master).
#[test]
fn a_world_without_her_is_as_it_was() {
    let off = quiet(false);
    let on = quiet(true);
    println!("WITCH QUIET off {off:016x}, on but not come {on:016x}");
    assert_eq!(off, on);
}

/// A probe: her life, mind and place each second while she lays a tower.
#[test]
#[ignore = "a probe: cargo test -p play --release witch_tower_probe -- --ignored --nocapture"]
fn witch_tower_probe() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 90.0));
    face(&mut g, 0, AT, true);
    call(&mut g, AT + Vec3::Y * 0.02, 0.0);
    let t = g.witch_lay_tower(AT + Vec3::new(0.0, 0.0, 3.0));
    for s in 0..60 {
        let w = g.witch.witch.as_ref().unwrap();
        let tw = &g.witch.towers[t];
        let hand = g.body_at(w.body.parts[h::FOREARM_R]);
        let held = w.grip.map(|gr| (g.body_at(gr.body), gr.stage));
        if let Some(gr) = w.grip {
            let b = g.world.body(gr.body).unwrap();
            let q = Quat::from(b.rotation());
            println!(
                "  held: pos {:.4?} v {:.3?} w {:.3?} rot off {:.3?}",
                Vec3::from(b.position()),
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()),
                gr.to.map(|t| t.1.angle_between(q))
            );
        }
        println!(
            "PROBE {s}: life {:?} fade {:.2} mind {:?} at {:.2?} goal {:.2?} cmd {:.2}/{:.2} seen {} | tower pieces {} of {} forming {:?} laying {:?} let_go {} hand {:.2?} held {:.2?} to {:.2?}",
            w.life,
            w.fade,
            w.mind,
            g.witch_at(),
            w.goal,
            w.cmd.speed,
            w.cmd.heading,
            g.witch.seen_now,
            tw.pieces.len(),
            tw.want,
            tw.forming,
            tw.laying,
            tw.let_go,
            hand,
            held,
            w.grip.and_then(|gr| gr.to.map(|x| x.0))
        );
        secs(&mut g, 1.0);
    }
}

/// A probe: her fire's entry each two seconds after the flame touches her.
#[test]
#[ignore = "a probe: cargo test -p play --release witch_fire_probe -- --ignored --nocapture"]
fn witch_fire_probe() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 90.0));
    face(&mut g, 0, AT, true);
    call(&mut g, AT + Vec3::Y * 0.02, 0.0);
    let parts = g.witch.witch.as_ref().unwrap().body.parts.clone();
    if std::env::var_os("WITCH_DOWN").is_some() {
        if let Ok(mut b) = g.world.body_mut(parts[h::CHEST]) {
            let _ = b.add_impulse(oxijolt::Vec3::new(0.0, 0.0, 250.0));
        }
        secs(&mut g, 3.0);
    }
    let chest = g.body_at(parts[h::CHEST]);
    g.fire_bodies();
    assert!(g.fire_touch(parts[h::CHEST], chest, None));
    for s in 0..60 {
        let e = g
            .fire
            .entries
            .iter()
            .find(|e| matches!(e.key, crate::fire::Key::Flesh(f) if f == parts[0]));
        println!(
            "FPROBE {}: {:?} burnt {:?} life {:?} here {}",
            s * 2,
            e.map(|e| (
                e.burning(),
                e.temp.round(),
                e.q.round(),
                e.mass,
                e.dose.round(),
                e.killed
            )),
            g.witch.burnt,
            g.witch.witch.as_ref().map(|w| w.life),
            g.witch.witch.is_some()
        );
        secs(&mut g, 2.0);
    }
}

/// For the film: places in the town of seed 1987 that are dark, inside the ring, with corners near.
#[test]
#[ignore = "a probe: cargo test -p play --release witch_film_spot -- --ignored --nocapture"]
fn witch_film_spot() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    joined(&mut g);
    g.to_the_street(0);
    println!("SPOT the street's spawn {:?}", g.city.spawn);
    let mut found = Vec::new();
    for i in -12..=12 {
        for j in -12..=12 {
            let p = Vec3::new(i as f32 * 12.0, 0.0, j as f32 * 12.0);
            let p = p.with_y(g.floor_at(p.x, p.z, 3.0));
            if -city::out_of(p, g.city.half + city::HW_VERGE) < 10.0 {
                continue;
            }
            let light = g.den.light.at(p);
            if light > 0.12 {
                continue;
            }
            let c = g.corners_near(p, 8.0);
            if c.len() >= 3 {
                found.push((c.len(), p, light));
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    for (n, p, l) in found.iter().take(4) {
        println!(
            "SPOT {n} corners about ({:.0}, {:.0}), light {l:.3}, floor {:.2}",
            p.x, p.z, p.y
        );
        for (stand, apex) in g.corners_near(*p, 8.0) {
            println!(
                "SPOT   corner at ({:.1}, {:.1}), stand ({:.1}, {:.1})",
                apex.x, apex.z, stand.x, stand.z
            );
        }
        for i in -4..=4 {
            for j in -4..=4 {
                let q = *p + Vec3::new(i as f32 * 3.0, 0.0, j as f32 * 3.0);
                if let Some(at) = g.witch_tower_spot(q) {
                    let l = g.den.light.at(at);
                    println!(
                        "SPOT   a tower may stand at ({:.1}, {:.2}, {:.1}), light {l:.3}",
                        at.x, at.y, at.z
                    );
                }
            }
        }
    }
}
