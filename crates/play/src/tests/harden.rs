//! The network's and the game's limits (D-159), measured: a flood is clipped at the socket and
//! at the game, a page that stops reading is let go with its queue bounded, joins past the caps
//! are refused and told why, a page left alone is let go, a message past `WS_MOST` ends only its
//! socket, input no page sends is dropped; orders, renames and contraptions wait their turn and
//! stay under their caps; dropped guns and names kept are bounded; the stats are written off the
//! game's thread; the lab's answers are made once a second; the welcome's parts that never change
//! are a gzipped file.

use super::*;
use crate::net::{self, Client, Lines, Most};
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tungstenite::{ClientRequestBuilder, Message};

/// What a stand-in game loop saw.
#[derive(Default)]
struct Seen {
    joins: usize,
    leaves: usize,
    names: usize,
    orders: usize,
    reports: usize,
    courts: usize,
    picks: usize,
    factory: usize,
    /// Dark magic's words (D-203).
    darks: usize,
    /// Orders to hacked robots (D-212).
    hacks: usize,
    /// The herd's orders (D-211).
    herds: usize,
    outs: Vec<net::Outbox>,
    /// The names the joins came under (D-157's second addition).
    join_names: Vec<String>,
}

/// A server of this build's network in front of a stand-in game loop: joins answered with a
/// welcome (their queues kept, for a test to send on), every other command counted.
fn server(lines: impl FnOnce(SyncSender<Cmd>) -> Lines) -> (SocketAddr, Lines, Arc<Mutex<Seen>>) {
    let (tx, rx) = mpsc::sync_channel::<Cmd>(net::CMDS_MOST);
    let lines = lines(tx);
    let seen = Arc::new(Mutex::new(Seen::default()));
    {
        let seen = seen.clone();
        std::thread::spawn(move || {
            let mut next = 1;
            while let Ok(cmd) = rx.recv() {
                let mut s = seen.lock().unwrap();
                match cmd {
                    Cmd::Join { tx, name, reply } => {
                        s.join_names.push(name);
                        let _ = tx.send(Out::Text(r#"{"t":"welcome"}"#.into()));
                        s.outs.push(tx);
                        s.joins += 1;
                        let _ = reply.send(next);
                        next += 1;
                    }
                    Cmd::Leave { .. } => s.leaves += 1,
                    Cmd::Name { .. } => s.names += 1,
                    Cmd::Order { .. } => s.orders += 1,
                    Cmd::Court { .. } => s.courts += 1,
                    Cmd::Pick { .. } => s.picks += 1,
                    Cmd::FactoryOrder { .. } => s.factory += 1,
                    Cmd::Dark { .. } => s.darks += 1,
                    Cmd::Hack { .. } => s.hacks += 1,
                    Cmd::Herd { .. } => s.herds += 1,
                    Cmd::Settings(ask) => {
                        s.reports += 1;
                        let _ = ask.reply.send(json!({"ok": true}));
                    }
                }
            }
        });
    }
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = l.local_addr().unwrap();
    {
        let lines = lines.clone();
        let page = repo_root().join("crates/play/web/index.html");
        std::thread::spawn(move || serve(l, lines, page));
    }
    (at, lines, seen)
}

type Ws = tungstenite::WebSocket<TcpStream>;

/// A page's socket, from `client` (a visitor's address, as Cloudflare names it to the router),
/// asking to play under a name, as every page must (D-157's second addition).
fn page(at: SocketAddr, client: Option<&str>) -> Ws {
    page_as(at, client, "?name=Tester")
}

/// A page's socket asking with `query` after `/ws`.
fn page_as(at: SocketAddr, client: Option<&str>, query: &str) -> Ws {
    let mut req = ClientRequestBuilder::new(format!("ws://{at}/ws{query}").parse().unwrap());
    if let Some(c) = client {
        req = req.with_header(net::CLIENT, c);
    }
    let stream = TcpStream::connect(at).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    tungstenite::client(req, stream).expect("the handshake").0
}

/// The next text a socket is sent, if any comes.
fn text(ws: &mut Ws) -> Option<String> {
    loop {
        match ws.read() {
            Ok(Message::Text(t)) => return Some(t.as_str().to_string()),
            Ok(Message::Close(_)) | Err(_) => return None,
            Ok(_) => {}
        }
    }
}

/// Until `f` holds, `secs` at most.
fn until(secs: f32, mut f: impl FnMut() -> bool) -> Option<f32> {
    let t0 = Instant::now();
    while t0.elapsed().as_secs_f32() < secs {
        if f() {
            return Some(t0.elapsed().as_secs_f32());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

/// 3,000 orders sent at once (the review's flood): the game is handed two, the page is let go
/// once it is past the messages any page sends, and nothing else waits.
#[test]
fn a_flood_of_orders_is_clipped_at_the_socket() {
    let (at, _, seen) = server(Lines::new);
    let mut ws = page(at, None);
    assert_eq!(text(&mut ws).as_deref(), Some(r#"{"t":"welcome"}"#));
    let order = r#"{"order": "build", "model": "jeep2"}"#;
    let mut sent = 0;
    for _ in 0..3000 {
        if ws.send(Message::Text(order.into())).is_err() {
            break;
        }
        sent += 1;
    }
    let left = until(10.0, || seen.lock().unwrap().leaves == 1);
    let s = seen.lock().unwrap();
    println!(
        "FLOOD: {sent} of 3000 orders sent before the socket ended; the game was handed {} orders; let go after {left:?} s",
        s.orders
    );
    assert!(s.orders <= 3, "{} orders reached the game", s.orders);
    assert!(left.is_some(), "the flooding page was not let go");
}

/// Every kind of message goes through its own bucket: a factory console's order as a terminal's,
/// a cab's pick as anything else, a court house change at the court house's 200 ms.
#[test]
fn every_kind_of_message_has_its_bucket() {
    let (at, _, seen) = server(Lines::new);
    let mut ws = page(at, None);
    let _ = text(&mut ws);
    let t0 = Instant::now();
    for i in 0..40 {
        for m in [
            r#"{"order": "factory", "model": "sedan"}"#.to_string(),
            r#"{"cab": "3"}"#.to_string(),
            format!(
                r#"{{"court": {{"kiosk": 5, "key": "brakes", "value": {}}}}}"#,
                2 + i % 2
            ),
        ] {
            ws.send(Message::Text(m.into())).unwrap();
        }
    }
    let secs = t0.elapsed().as_secs_f64();
    std::thread::sleep(Duration::from_millis(500));
    let s = seen.lock().unwrap();
    println!(
        "KINDS: 40 of each in {secs:.3} s: {} factory orders, {} picks, {} court changes handed to the game; leaves {}",
        s.factory, s.picks, s.courts, s.leaves
    );
    // (each bucket's burst, and what it gives back in the time the 120 took)
    let back = |rate: f64| (secs * rate).ceil() as usize;
    assert!(s.factory <= 2 + back(0.5), "{}", s.factory);
    assert!(s.picks <= 5 + back(1.0), "{}", s.picks);
    assert!(
        s.courts <= 1 + back(1000.0 / crate::court::MESSAGE_GAP_MS as f64),
        "{}",
        s.courts
    );
    assert!(s.factory >= 1 && s.picks >= 1 && s.courts >= 1);
    assert_eq!(
        (s.orders, s.leaves),
        (0, 0),
        "120 messages are within a page's own"
    );
}

/// Dark magic's words (D-203) through their own bucket: two at once, then one every 5 s.
#[test]
fn dark_magic_words_have_their_bucket() {
    let (at, _, seen) = server(Lines::new);
    let mut ws = page(at, None);
    let _ = text(&mut ws);
    let t0 = Instant::now();
    for i in 0..20 {
        let m = format!(r#"{{"dark": {{"words": "make it heavier {i}"}}}}"#);
        ws.send(Message::Text(m.into())).unwrap();
    }
    let secs = t0.elapsed().as_secs_f64();
    std::thread::sleep(Duration::from_millis(300));
    let s = seen.lock().unwrap();
    println!(
        "DARK: 20 sent in {secs:.3} s: {} handed to the game",
        s.darks
    );
    assert!(
        s.darks >= 1 && s.darks <= 2 + (secs * 0.2).ceil() as usize,
        "{}",
        s.darks
    );
    assert_eq!(s.leaves, 0);
}

/// D-211: the herd's orders from command mode have their own bucket (8, then 4 a second): a page
/// clicking 40 at once is handed to the game no more than that, and is not let go for it.
#[test]
fn herd_orders_have_their_bucket() {
    let (at, _, seen) = server(Lines::new);
    let mut ws = page(at, None);
    let _ = text(&mut ws);
    let t0 = Instant::now();
    for i in 0..40 {
        let m = format!(r#"{{"herd": {{"units": [{i}], "dir": [0, -0.3, -1]}}}}"#);
        ws.send(Message::Text(m.into())).unwrap();
    }
    let secs = t0.elapsed().as_secs_f64();
    std::thread::sleep(Duration::from_millis(300));
    let s = seen.lock().unwrap();
    println!(
        "HERD: 40 orders sent in {secs:.3} s: {} handed to the game",
        s.herds
    );
    assert!(
        s.herds >= 1 && s.herds <= 8 + (secs * 4.0).ceil() as usize,
        "{}",
        s.herds
    );
    assert_eq!(s.leaves, 0);
}

/// D-212: orders to hacked robots have their own bucket (8, then 4 a second): a page clicking 40 at
/// once is handed to the game no more than that, and is not let go for it.
#[test]
fn hack_orders_have_their_bucket() {
    let (at, _, seen) = server(Lines::new);
    let mut ws = page(at, None);
    let _ = text(&mut ws);
    let t0 = Instant::now();
    for i in 0..40 {
        let m = format!(r#"{{"hack": {{"do": "go", "units": ["r{i}"], "dir": [0, -0.3, -1]}}}}"#);
        ws.send(Message::Text(m.into())).unwrap();
    }
    let secs = t0.elapsed().as_secs_f64();
    std::thread::sleep(Duration::from_millis(300));
    let s = seen.lock().unwrap();
    println!(
        "HACK: 40 orders sent in {secs:.3} s: {} handed to the game",
        s.hacks
    );
    assert!(
        s.hacks >= 1 && s.hacks <= 8 + (secs * 4.0).ceil() as usize,
        "{}",
        s.hacks
    );
    assert_eq!(s.leaves, 0);
}

/// A page whose socket reads nothing: its queue never holds more than `QUEUE_MOST`, snapshots
/// past `QUEUE_SOFT` are dropped, and it is let go (behind, or too much waiting) within seconds.
#[test]
fn a_page_that_stops_reading_is_let_go_and_its_queue_stays_bounded() {
    let (at, _, seen) = server(Lines::new);
    for (what, droppable) in [("snapshots", true), ("must-arrive", false)] {
        let ws = page(at, None);
        let k = until(5.0, || seen.lock().unwrap().outs.len() >= 1).map(|_| ());
        assert!(k.is_some());
        let out = {
            let mut s = seen.lock().unwrap();
            let o = s.outs.pop().unwrap();
            s.leaves = 0;
            o
        };
        let chunk = vec![7u8; 256 << 10];
        let t0 = Instant::now();
        let mut most = 0;
        while !out.pipe.closed() && t0.elapsed() < Duration::from_secs(20) {
            let o = if droppable {
                out.offer(Out::Bin(chunk.clone()))
            } else {
                out.send(Out::Text(String::from_utf8(chunk.clone()).unwrap()))
            };
            most = most.max(out.pipe.queued());
            if o.is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let secs = t0.elapsed().as_secs_f32();
        let left = until(10.0, || seen.lock().unwrap().leaves == 1);
        println!(
            "STALL ({what}): let go after {secs:.1} s ({:?}), most queued {:.1} MB, {} snapshots dropped, the leave after {left:?} s",
            out.pipe.why(),
            most as f64 / 1e6,
            out.pipe.dropped.load(Ordering::Relaxed)
        );
        assert!(out.pipe.closed(), "{what}: not let go in 20 s");
        assert!(most <= net::QUEUE_MOST, "{what}: {most} bytes queued");
        if droppable {
            assert!(most <= net::QUEUE_SOFT + chunk.len(), "{most}");
        }
        assert!(left.is_some(), "{what}: no leave");
        drop(ws);
    }
}

/// No one plays without a name (D-157's second addition; the owner: "it should just expect you to
/// add a name to play"): a socket asking with none, with one of spaces or of nothing a name keeps,
/// is told why (the word "name") and closed, and the game never hears of it; each counts against
/// its place's joins as any join does (D-159), so asking again and again without one is soon "too
/// soon"; one with a name joins under it, cleaned.
#[test]
fn a_page_with_no_name_is_not_let_in() {
    let most = Most {
        conns: 64,
        players: 4,
        per_client: 2,
        joins_burst: 3.0,
        join_every: Duration::from_secs(60),
    };
    let (at, _, seen) = server(|tx| Lines {
        admit: net::Admit::new(most),
        ..Lines::new(tx)
    });
    let a = Some("192.0.2.9");
    let mut told = Vec::new();
    for q in ["", "?name=%20%20", "?name=%3C%3E%2F"] {
        let mut ws = page_as(at, a, q);
        let bye = text(&mut ws).unwrap_or_default();
        println!("NAMES: /ws{q} told {bye}");
        told.push(bye);
    }
    assert!(
        told.iter()
            .all(|b| b.contains(r#""word":"name""#) && b.contains("Type your name")),
        "{told:?}"
    );
    // (three nameless asks spent the place's burst of three: the fourth, named, is too soon)
    let mut late = page_as(at, a, "?name=Ann");
    let bye = text(&mut late).unwrap_or_default();
    assert!(bye.contains("too soon"), "{bye}");
    assert_eq!(
        seen.lock().unwrap().joins,
        0,
        "the game heard of a nameless page"
    );
    // another place, named: in, under its name cleaned
    let mut ann = page_as(at, Some("192.0.2.10"), "?name=%20Ann%20%3Cb%3E");
    assert!(text(&mut ann).is_some_and(|t| t.contains("welcome")));
    until(5.0, || seen.lock().unwrap().joins >= 1);
    assert_eq!(seen.lock().unwrap().join_names, ["Ann b"]);
}

/// Joins past the game's size, past one place's share, and too often from one place are refused,
/// each told why on its socket; another place still joins.
#[test]
fn joins_past_the_caps_are_refused_and_told_why() {
    let most = Most {
        conns: 64,
        players: 4,
        per_client: 2,
        joins_burst: 3.0,
        join_every: Duration::from_secs(60),
    };
    let (at, _, seen) = server(|tx| Lines {
        admit: net::Admit::new(most),
        ..Lines::new(tx)
    });
    let a = Some("192.0.2.1");
    let mut one = page(at, a);
    let mut two = page(at, a);
    assert!(text(&mut one).is_some_and(|t| t.contains("welcome")));
    assert!(text(&mut two).is_some_and(|t| t.contains("welcome")));
    let mut three = page(at, a);
    let bye = text(&mut three).unwrap_or_default();
    println!("JOINS: a third from one place told {bye}");
    assert!(
        bye.contains(r#""t":"bye""#) && bye.contains("full"),
        "{bye}"
    );
    // one leaves: a place again (the third join of the burst); another leaves, and the fourth
    // join in a minute is too soon
    drop(one);
    until(5.0, || seen.lock().unwrap().leaves >= 1);
    let mut four = page(at, a);
    assert!(text(&mut four).is_some_and(|t| t.contains("welcome")));
    drop(two);
    until(5.0, || seen.lock().unwrap().leaves >= 2);
    let mut again = page(at, a);
    let bye = text(&mut again).unwrap_or_default();
    println!("JOINS: the fourth join from one place in a minute told {bye}");
    assert!(bye.contains("too soon"), "{bye}");
    // another place joins; the game's four
    let b = Some("2001:db8:7:7::1");
    let mut five = page(at, b);
    let mut six = page(at, Some("2001:db8:7:7::2"));
    let mut seven = page(at, None);
    assert!(text(&mut five).is_some_and(|t| t.contains("welcome")));
    let bye = text(&mut six).unwrap_or_default();
    assert!(bye.contains("welcome"), "the same /64's second: {bye}");
    assert!(text(&mut seven).is_some_and(|t| t.contains("welcome")));
    let mut eight = page(at, Some("192.0.2.9"));
    let bye = text(&mut eight).unwrap_or_default();
    println!("JOINS: a fifth in a game of four told {bye}");
    assert!(bye.contains("full") && bye.contains("4 players"), "{bye}");
    assert_eq!(seen.lock().unwrap().joins, 6);
    drop((four, five, six, seven));
}

/// A page that sends the same input for `idle` is told and let go; one whose input changes
/// stays.
#[test]
fn a_page_left_alone_is_let_go() {
    let (at, _, seen) = server(|tx| Lines {
        idle: Duration::from_millis(1500),
        ..Lines::new(tx)
    });
    let mut alone = page(at, None);
    let mut busy = page(at, None);
    let (_, _) = (text(&mut alone), text(&mut busy));
    let t0 = Instant::now();
    let mut bye = None;
    let mut i = 0;
    while t0.elapsed() < Duration::from_secs(6) && bye.is_none() {
        i += 1;
        let _ = alone.send(Message::Text(r#"{"f": 0, "yaw": 1.0}"#.into()));
        let _ = busy.send(Message::Text(format!(r#"{{"f": 0, "yaw": {i}}}"#).into()));
        alone
            .get_ref()
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        if let Ok(Message::Text(t)) = alone.read() {
            bye = Some((t.as_str().to_string(), t0.elapsed().as_secs_f32()));
        }
    }
    let leaves = seen.lock().unwrap().leaves;
    println!("IDLE: told {bye:?}; leaves {leaves}");
    let (bye, secs) = bye.expect("told nothing");
    assert!(bye.contains(r#""word":"idle""#), "{bye}");
    assert!((1.4..4.0).contains(&secs), "{secs}");
    assert!(until(5.0, || seen.lock().unwrap().leaves == 1).is_some());
    assert!(busy.send(Message::Text(r#"{"f": 1}"#.into())).is_ok());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(seen.lock().unwrap().leaves, 1, "the busy one stays");
}

/// A message past `WS_MOST` ends its own socket and nothing else; input with a number no page
/// sends is dropped, the page's next good input kept.
#[test]
fn a_message_past_ws_most_ends_only_its_socket_and_bad_input_is_dropped() {
    let (at, _, seen) = server(Lines::new);
    let mut big = page(at, None);
    let mut good = page(at, None);
    let (_, _) = (text(&mut big), text(&mut good));
    let name = format!(r#"{{"name": "{}"}}"#, "<".repeat(WS_MOST + 1));
    let _ = big.send(Message::Text(name.into()));
    assert!(until(5.0, || seen.lock().unwrap().leaves == 1).is_some());
    assert_eq!(seen.lock().unwrap().names, 0);
    // (this build's serde refuses a number past an f32's range, 1e39, as no input at all; one
    // within it but no page's, 3e38, and an infinite one, are not sane)
    assert!(serde_json::from_str::<Input>(r#"{"yaw": 1e39, "f": 1.0}"#).is_err());
    let far: Input = serde_json::from_str(r#"{"yaw": 3e38, "f": 1.0}"#).unwrap();
    assert!(far.yaw.is_finite() && !far.sane());
    let wide: Input = serde_json::from_str(r#"{"sway": [0.0, 1e7]}"#).unwrap();
    assert!(!wide.sane());
    let inf = Input {
        pitch: f32::INFINITY,
        ..Input::default()
    };
    assert!(!inf.sane());
    let nan = Input {
        aimed: Some([0.0, f32::NAN]),
        ..Input::default()
    };
    assert!(!nan.sane());
    let fine: Input = serde_json::from_str(r#"{"yaw": 1234.5, "f": 1.0}"#).unwrap();
    assert!(fine.sane());
    let out_of = |s: &Seen| s.outs[1].take_input();
    good.send(Message::Text(r#"{"yaw": 3e38, "f": 1.0}"#.into()))
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        out_of(&seen.lock().unwrap()).is_none(),
        "a yaw of 3e38 kept"
    );
    good.send(Message::Text(r#"{"yaw": 2.0, "f": 1.0}"#.into()))
        .unwrap();
    let mut kept = None;
    until(3.0, || {
        kept = out_of(&seen.lock().unwrap());
        kept.is_some()
    });
    assert_eq!(kept.map(|i| i.yaw), Some(2.0));
    // (input is never a command: the latest only, read by the game)
    let flood = r#"{"f": 1.0, "yaw": 0.5}"#;
    for _ in 0..100 {
        good.send(Message::Text(flood.into())).unwrap();
    }
    std::thread::sleep(Duration::from_millis(300));
    let s = seen.lock().unwrap();
    assert_eq!(s.leaves, 1, "a page's input at its own rate is fine");
    assert_eq!((s.names, s.orders, s.reports), (0, 0, 0));
}

/// The lab's stats and settings are made by the game once a second for every reader.
#[test]
fn the_lab_s_answers_are_made_once_a_second() {
    let cache = net::LabCache::default();
    let made = std::cell::Cell::new(0);
    let make = || {
        made.set(made.get() + 1);
        Some(json!({"n": made.get()}))
    };
    let a = cache.get(net::LabRead::Stats, make).unwrap();
    for _ in 0..50 {
        assert_eq!(cache.get(net::LabRead::Stats, make).unwrap(), a);
    }
    assert_eq!(made.get(), 1, "fifty reads, one answer made");
    cache.put(net::LabRead::Settings, &json!({"changed": true}));
    assert_eq!(
        cache.get(net::LabRead::Settings, make).unwrap()["changed"],
        true
    );
    std::thread::sleep(net::LAB_FRESH + Duration::from_millis(50));
    assert_eq!(cache.get(net::LabRead::Stats, make).unwrap()["n"], 2);
}

/// A game, its first player beside the dealership's terminal.
fn at_the_dealer() -> (Game, u32, mpsc::Receiver<Out>) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    let id = g.join(tx);
    let dealer = g.city.dealer.clone().expect("a dealership");
    let cid = g.players[0].character.unwrap();
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(Vec3::new(dealer.kiosk[0], 0.2, dealer.kiosk[2] - 1.0)))
        .unwrap();
    g.step();
    (g, id, rx)
}

fn said(rx: &mpsc::Receiver<Out>) -> Vec<String> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .filter_map(|m| match m {
            Out::Text(t) if t.contains(r#""t":"said""#) => serde_json::from_str::<Value>(&t)
                .ok()
                .and_then(|v| v["text"].as_str().map(str::to_string)),
            _ => None,
        })
        .collect()
}

/// Fifty orders in one tick build one car; a second after, the next is worked; with every car
/// it built driven, it builds none (the cap fell through to a new slot before).
#[test]
fn orders_wait_their_turn_and_the_built_cap_holds() {
    let (mut g, id, rx) = at_the_dealer();
    let order = |m: &str| shop::Order {
        order: "build".into(),
        model: Some(m.into()),
        paint: None,
    };
    let n0 = g.vehs.len();
    let t0 = Instant::now();
    for _ in 0..50 {
        g.order(id, order("jeep2"));
    }
    let took = t0.elapsed();
    let first = said(&rx);
    println!(
        "ORDERS: 50 in a tick built {} ({:.1} ms); said {:?}",
        g.vehs.len() - n0,
        took.as_secs_f64() * 1000.0,
        first.iter().collect::<std::collections::BTreeSet<_>>()
    );
    assert_eq!(g.vehs.len(), n0 + 1);
    assert!(first.iter().any(|t| t.contains("One at a time")));
    for _ in 0..shop::ORDER_GAP {
        g.step();
    }
    g.order(id, order("sedan"));
    assert_eq!(g.vehs[n0].model, "sedan", "the one on the pad made anew");
    // every car it built driven: none built
    let mut kept = Vec::new();
    for i in 0..6 {
        let file = {
            let mut f = vehicle::load(&repo_root().join(vehicle::model_path("jeep2"))).unwrap();
            tune(&mut f);
            f
        };
        let at = Vec3::new(-100.0 - 6.0 * i as f32, 0.0, 180.0);
        let floor = g.floor_at(at.x, at.z, 3.0);
        let slot = g
            .spawn_vehicle(
                "jeep2",
                file,
                g.vehs.len() as u32 + 1,
                at.with_y(floor),
                0.0,
                false,
                None,
            )
            .unwrap();
        kept.push(slot);
    }
    g.built = kept.iter().map(|&s| (s, 0)).collect();
    for &s in &kept {
        let (tx, rx2) = mpsc::channel();
        drop(rx2);
        g.join(tx);
        let k = g.players.len() - 1;
        g.players[k].mode = Mode::Drive { veh: s };
    }
    // (the pad cleared: the sedan taken away)
    g.despawn_vehicle(n0);
    g.built.retain(|b| b.0 != n0);
    g.tick += shop::ORDER_GAP;
    let n1 = g.vehs.len();
    let _ = said(&rx);
    g.order(id, order("jeep2"));
    let told = said(&rx);
    println!("ORDERS: every built car driven: {told:?}");
    assert_eq!(g.vehs.len(), n1, "a car built past the cap");
    assert!(told.iter().any(|t| t.contains("being driven")), "{told:?}");
}

/// A contraption is taken out once a second, and what players make stays under `MADE_EACH` a
/// player and `MADE_MOST` in all, the oldest going first; what is in hand never goes, and with
/// nothing that can, a take is refused.
#[test]
fn contraptions_wait_their_turn_and_stay_under_their_caps() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..3 {
        let (tx, rx) = mpsc::channel();
        drop(rx);
        g.join(tx);
    }
    g.step();
    let piece = |i: usize| Piece {
        vis: Vis {
            kind: "box",
            dims: [0.1, 0.1, 0.1],
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour: json!({"hex": "#888888"}),
        },
        mass: 5.0,
        mat: "wood",
        at: Vec3::new((i % 8) as f32 * 0.25, (i / 8) as f32 * 0.25, 0.0),
        rot: Quat::IDENTITY,
        dress: Vec::new(),
    };
    let template = Stored {
        name: "forty".into(),
        pieces: (0..SELECT_MOST).map(piece).collect(),
        ties: Vec::new(),
        template: true,
    };
    for k in 0..3 {
        g.players[k].inventory.push(template.clone());
    }
    let made = |g: &Game, by: Option<u32>| {
        g.tidy
            .made
            .iter()
            .filter(|m| by.is_none_or(|b| m.by == Some(b)))
            .filter(|m| g.objs[m.obj].alive)
            .count()
    };
    let take = |g: &mut Game, k: usize| {
        let at = Vec3::new(20.0 * k as f32 - 20.0, 30.0, 250.0);
        g.take_out(k, 0, at, Vec3::NEG_Z, false);
    };
    // once a second: ten asks in a tick, one take
    for _ in 0..10 {
        take(&mut g, 0);
    }
    let a = g.players[0].id;
    assert_eq!(made(&g, Some(a)), SELECT_MOST);
    // five takes a second apart: three's worth kept, the oldest gone
    let first: Vec<usize> = g.tidy.made.iter().map(|m| m.obj).collect();
    for _ in 0..4 {
        g.tick += tidy::TAKE_GAP;
        take(&mut g, 0);
    }
    println!("MADE: player A took 5 of 40: {} kept", made(&g, Some(a)));
    assert_eq!(made(&g, Some(a)), tidy::MADE_EACH);
    assert!(
        first.iter().all(|&o| !g.objs[o].alive),
        "the oldest went first"
    );
    // two more players: all of them under `MADE_MOST`
    for k in 1..3 {
        for _ in 0..3 {
            g.tick += tidy::TAKE_GAP;
            take(&mut g, k);
        }
    }
    let alive_bodies = g
        .objs
        .iter()
        .filter(|o| o.alive && o.body.is_some())
        .count();
    println!(
        "MADE: three players' takes: {} made kept in all ({} each), {alive_bodies} live bodies in the world",
        made(&g, None),
        (0..3)
            .map(|k| made(&g, Some(g.players[k].id)).to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
    assert!(made(&g, None) <= tidy::MADE_MOST);
    // everything made in hand (each picked out by its maker): nothing can go to make room
    // past `MADE_MOST`, so a take is refused and nothing in hand goes
    let mut held = Vec::new();
    for k in 0..3 {
        let id = g.players[k].id;
        let mine: Vec<BodyId> = g
            .tidy
            .made
            .iter()
            .filter(|m| m.by == Some(id) && g.objs[m.obj].alive)
            .map(|m| m.body)
            .collect();
        held.extend(mine.iter().copied());
        g.players[k].selected = mine;
    }
    let before = made(&g, None);
    g.tick += tidy::TAKE_GAP;
    take(&mut g, 0);
    assert_eq!(made(&g, None), before, "a take with everything in hand");
    assert!(
        held.iter()
            .all(|b| g.objs.iter().any(|o| o.alive && o.body == Some(*b)))
    );
}

/// Guns the dead drop past `DROPPED_MOST` go oldest first; one left `DROPPED_LIES` goes once
/// nobody sees it.
#[test]
fn dropped_guns_stay_under_their_cap() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    g.step();
    let guns0 = g.guns.len();
    let feet = Vec3::new(0.0, g.floor_at(0.0, 300.0, 3.0), 300.0);
    for _ in 0..40 {
        g.players[0].gun = Some(guns::Gun::full(guns::Kind::Rifle));
        g.drop_guns(0, feet);
    }
    assert_eq!(g.guns.len(), guns0 + 40);
    // (at the next look)
    while g.tick % tidy::EVERY != 0 {
        g.tick += 1;
    }
    g.tidy_made();
    println!(
        "GUNS: 40 dropped, {} lying after the look (the town's own {guns0})",
        g.guns.len()
    );
    assert_eq!(g.guns.len(), guns0 + tidy::DROPPED_MOST);
    assert_eq!(g.tidy.dropped.len(), tidy::DROPPED_MOST);
}

/// Renames: one a `NAME_GAP`, the latest asked taken when it is up; a name is written to the
/// stats' files only once kept (held `KEEP_AFTER`, or died under), each file keeps at most
/// `NAMES_MOST` names, and the writes happen off the game's thread.
#[test]
fn renames_wait_and_names_are_kept_only_after_play() {
    let dir = repo_root()
        .join("train/runs")
        .join(format!("harden-names-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("stats.json");
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.stats = stats::Stats::open(Some(path.clone()));
    g.stats.write_off_thread();
    let (tx, rx) = mpsc::channel();
    let id = g.join(tx);
    let names_sent = |rx: &mpsc::Receiver<Out>| {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|m| matches!(m, Out::Text(t) if t.contains(r#""t":"names""#)))
            .count()
    };
    let _ = names_sent(&rx);
    for i in 0..20 {
        g.set_name(id, &format!("kid{i}"), None);
    }
    let sent = names_sent(&rx);
    assert_eq!(g.players[0].name, "kid0");
    assert_eq!(
        sent, 1,
        "twenty renames in a tick sent the names {sent} times"
    );
    for _ in 0..NAME_GAP {
        g.step();
    }
    assert_eq!(
        g.players[0].name, "kid19",
        "the latest asked, once the gap was up"
    );
    // not kept yet: counted here, not written
    g.tally(Some(id), "shots", 3.0);
    for _ in 0..60 {
        g.step();
    }
    g.stats.flush_soon();
    assert!(g.stats.settle(Duration::from_secs(5)));
    let counts = || {
        std::fs::read_to_string(dir.join("counts.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .unwrap_or(Value::Null)
    };
    assert!(counts()["players"].get("kid19").is_none(), "{}", counts());
    assert_eq!(
        g.stats.counts().players["kid19"]["shots"],
        3.0,
        "on the board here"
    );
    // held long enough: kept, with what it counted
    g.tick += stats::KEEP_AFTER;
    for _ in 0..60 {
        g.step();
    }
    g.stats.flush_soon();
    assert!(g.stats.settle(Duration::from_secs(5)));
    println!("NAMES: kept after play: {}", counts()["players"]["kid19"]);
    assert_eq!(counts()["players"]["kid19"]["shots"], 3.0);
    // the deaths' file keeps `NAMES_MOST` names, the most deaths
    let mut s = stats::Stats::open(Some(path.clone()));
    s.write_off_thread();
    let t0 = Instant::now();
    for i in 0..(stats::NAMES_MOST + 50) {
        for _ in 0..(1 + i % 3) {
            s.died(&format!("n{i:03}"), true, Cause::Other);
        }
    }
    let handed = t0.elapsed();
    assert!(s.settle(Duration::from_secs(20)));
    let deaths: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let kept = deaths["deaths"].as_object().unwrap();
    let with = |n: u64| kept.values().filter(|d| d["other"] == n).count();
    let least = (with(1), with(2), with(3));
    println!(
        "NAMES: {} deaths of {} names handed to the writer in {:.1} ms; the file keeps {} names (with 1, 2 and 3 deaths: {least:?})",
        (0..stats::NAMES_MOST + 50)
            .map(|i| 1 + i % 3)
            .sum::<usize>(),
        stats::NAMES_MOST + 50,
        handed.as_secs_f64() * 1000.0,
        kept.len()
    );
    assert_eq!(kept.len(), stats::NAMES_MOST);
    // (84 names had one death, 83 two and 83 three: the 50 dropped were of the fewest)
    assert_eq!(
        least,
        (34, 83, 83),
        "the names with the fewest deaths went first"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// One sender's gap is kept by where their connection came from, so a page opened again is the
/// same sender; senders from outside the tailnet have their own share of the hour's feedback.
#[test]
fn a_report_s_gap_is_kept_by_where_it_came_from() {
    let dir = repo_root()
        .join("train/runs")
        .join(format!("harden-reports-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.lab.dir = Some(dir.clone());
    let from = |id: u32, ip: &str, tailnet: bool| report::By::Game {
        id,
        tailnet,
        rate: Client::Public(ip.into()).rate_key(),
    };
    let ok = |v: &Value| v["ok"] == true;
    assert!(ok(&g.feedback(&from(1, "192.0.2.1", false), "one")));
    let again = g.feedback(&from(2, "192.0.2.1", false), "the page opened again");
    println!("REPORTS: the same place again at once: {again}");
    assert!(!ok(&again));
    // twenty from twenty places outside, then the hour's share is used
    let mut kept = 1;
    for i in 2..40 {
        if ok(&g.feedback(&from(10 + i, &format!("192.0.2.{i}"), false), "hi")) {
            kept += 1;
        }
    }
    let tailnet = g.feedback(&from(99, "100.64.0.9", true), "the owner's");
    println!("REPORTS: kept from outside in an hour: {kept}; the tailnet's after: {tailnet}");
    assert_eq!(kept, 20);
    assert!(ok(&tailnet), "the owner's share was used up from outside");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The welcome's parts that never change are one gzipped file (the town and the meshes), and a
/// welcome that names it carries neither; one without (a test's game) carries both.
#[test]
fn the_welcome_s_town_and_meshes_are_a_gzipped_file() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.step();
    let plain = g.welcome(1);
    let (json, meshes) = g.world_json();
    let world = Arc::new(net::World::default());
    let key = world.set(json.clone());
    let gz = world.gz_of(&key).expect("the file");
    assert!(world.gz_of("nothing").is_none());
    let mut back = String::new();
    flate2::read::GzDecoder::new(&gz[..])
        .read_to_string(&mut back)
        .unwrap();
    assert_eq!(back, json);
    g.world_file = Some((key.clone(), meshes));
    let lean = g.welcome(1);
    let v: Value = serde_json::from_str(&lean).unwrap();
    println!(
        "WELCOME: {:.2} MB whole; with the world's file {:.2} MB, the file {:.2} MB gzipped ({:.2} MB plain), {meshes} meshes",
        plain.len() as f64 / 1e6,
        lean.len() as f64 / 1e6,
        gz.len() as f64 / 1e6,
        json.len() as f64 / 1e6
    );
    assert_eq!(v["world"], key);
    assert!(v["city"].is_null() && v["meshes"].as_array().is_some_and(|m| m.is_empty()));
    assert!(v["objs"].as_array().is_some_and(|o| !o.is_empty()));
    let whole: Value = serde_json::from_str(&plain).unwrap();
    assert!(whole["world"].is_null() && whole["city"].is_object());
    assert!(lean.len() * 3 < plain.len());
    // over HTTP: gzipped, kept by the browser
    let (at, lines, _) = server(Lines::new);
    let key = lines.world.set(json);
    let mut s = TcpStream::connect(at).unwrap();
    // (the head in one write, as a browser sends it; in pieces, `a_head_in_pieces_is_answered_whole`)
    s.write_all(format!("GET /world/{key}.json HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes())
        .unwrap();
    let mut got = Vec::new();
    s.read_to_end(&mut got).unwrap();
    let head = String::from_utf8_lossy(&got[..got.len().min(400)]).to_string();
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("Content-Encoding: gzip") && head.contains("immutable"));
    assert_eq!(got.len() - (head.find("\r\n\r\n").unwrap() + 4), gz.len());
}

/// D-161's addition: a request's head that comes in pieces is answered once it is whole. Three
/// writes 50 ms apart (the server took the head it had at its first look, and answered "GET
/// /world/" with a 404): the world's file, gzipped, as whole.
#[test]
fn a_head_in_pieces_is_answered_whole() {
    let (at, lines, _) = server(Lines::new);
    let json = format!(
        "{{\"city\":{{\"seed\":1987}},\"meshes\":[{}]}}",
        "0,".repeat(5000) + "0"
    );
    let key = lines.world.set(json);
    let gz = lines.world.gz_of(&key).expect("the file");
    let head = format!("GET /world/{key}.json HTTP/1.1\r\nHost: x\r\n\r\n");
    let (a, b) = (11, head.len() - 10);
    let mut s = TcpStream::connect(at).unwrap();
    s.set_nodelay(true).unwrap();
    let t0 = Instant::now();
    for piece in [&head[..a], &head[a..b], &head[b..]] {
        s.write_all(piece.as_bytes()).unwrap();
        s.flush().unwrap();
        std::thread::sleep(Duration::from_millis(50));
    }
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let mut got = Vec::new();
    s.read_to_end(&mut got).unwrap();
    let said = String::from_utf8_lossy(&got[..got.len().min(400)]).to_string();
    println!(
        "HEAD in three pieces 50 ms apart ({:?}, ...): answered in {:.3} s, {}",
        &head[..a],
        t0.elapsed().as_secs_f32(),
        said.lines().next().unwrap_or("")
    );
    assert!(said.starts_with("HTTP/1.1 200"), "{said}");
    assert!(said.contains("Content-Encoding: gzip") && said.contains("immutable"));
    assert_eq!(got.len() - (said.find("\r\n\r\n").unwrap() + 4), gz.len());
}
