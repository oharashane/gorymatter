//! Multiplayer through the real socket code (D-161; the owner, 2026-11-12: "do we have tests around
//! multiplayer? interacting, seeing updates, seeing players move correctly, seeing other players
//! drive, being in a car driven by others, etc?").
//!
//! A game of this build behind this build's network (`serve`, `net::Session`, the game loop's own
//! `take_commands`, `step` and `send_out`, at the server's 60 ticks a second), and two clients on
//! real sockets speaking the page's protocol (its JSON, the snapshot's bytes): they name themselves,
//! see each other, one walks while the other watches, one drives with the other beside them, one
//! orders a painted car, one shoots the other, the shot one starts again, and one leaves. Each check
//! is made from what a client was sent. The page itself, drawing all this in three browsers, is
//! `train/runs/mp/mp.js`.

use super::*;
use crate::net::{self, Lines};
use crate::seats::Car;
use crate::seats::tests::put;
use std::collections::HashMap;
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tungstenite::Message;

/// Something done to the game between two ticks, on its own thread (a test's setting of the scene:
/// where a car is, who stands where); its answer back.
type Job = Box<dyn FnOnce(&mut Game) -> Value + Send>;

/// A game behind this build's network, stepped at 60 ticks a second on a thread of its own.
struct Server {
    at: SocketAddr,
    jobs: Sender<(Job, Sender<Value>)>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Server {
    fn start() -> Server {
        let (cmd_tx, cmd_rx) = mpsc::sync_channel::<Cmd>(net::CMDS_MOST);
        let lines = Lines::new(cmd_tx);
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        {
            let lines = lines.clone();
            let page = repo_root().join("crates/play/web/index.html");
            std::thread::spawn(move || serve(l, lines, page));
        }
        let (jobs, job_rx) = mpsc::channel::<(Job, Sender<Value>)>();
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = mpsc::channel();
        let thread = {
            let stop = stop.clone();
            std::thread::spawn(move || {
                let mut g = Game::new(1987, &repo_root()).expect("a game");
                // (open ground far from the town, as `seats::tests::two_aboard` has it)
                g.world
                    .create_body(
                        &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 1500.0)).unwrap(),
                        &BodySettings::new_static()
                            .position(RVec3::new(1000.0, -1.0, 0.0))
                            .friction(0.9),
                    )
                    .unwrap();
                let _ = ready_tx.send(());
                let dt = Duration::from_secs_f32(DT);
                let mut next = Instant::now();
                while !stop.load(Ordering::Relaxed) {
                    while let Ok((job, reply)) = job_rx.try_recv() {
                        let _ = reply.send(job(&mut g));
                    }
                    g.take_commands(&cmd_rx);
                    g.step();
                    g.send_out();
                    next += dt;
                    let now = Instant::now();
                    if next > now {
                        std::thread::sleep(next - now);
                    } else {
                        next = now;
                    }
                }
            })
        };
        ready_rx.recv().expect("the game made");
        Server {
            at,
            jobs,
            stop,
            thread: Some(thread),
        }
    }

    /// `f` done to the game between two ticks; its answer.
    fn run(&self, f: impl FnOnce(&mut Game) -> Value + Send + 'static) -> Value {
        let (tx, rx) = mpsc::channel();
        self.jobs.send((Box::new(f), tx)).unwrap();
        rx.recv_timeout(Duration::from_secs(60))
            .expect("the job done")
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// A player's record in a snapshot, as a client reads it (`seats::tests::RECORD`'s layout).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rec {
    id: u32,
    mode: u8,
    veh: u16,
    /// The object the player's eyes ride (a seat's, riding; `u16::MAX` on foot).
    eye: u16,
    feet: [f32; 3],
}

/// A snapshot's tick, the poses sent in it, and the players' records.
struct Snap {
    tick: u32,
    poses: HashMap<u16, [f32; 7]>,
    players: Vec<Rec>,
}

fn parse(b: &[u8]) -> Snap {
    let u16_at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    let f32_at = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let tick = u32::from_le_bytes(b[0..4].try_into().unwrap());
    let n = u16_at(4) as usize;
    let mut o = 6;
    let mut poses = HashMap::new();
    for _ in 0..n {
        let id = u16_at(o);
        let mut a = [0.0; 7];
        for (k, v) in a.iter_mut().enumerate() {
            *v = f32_at(o + 2 + k * 4);
        }
        poses.insert(id, a);
        o += 30;
    }
    let np = b[o] as usize;
    o += 1;
    let players = (0..np)
        .map(|k| {
            let r = o + k * 43;
            Rec {
                id: u16_at(r) as u32,
                mode: b[r + 2],
                veh: u16_at(r + 3),
                eye: u16_at(r + 5),
                feet: [f32_at(r + 7), f32_at(r + 11), f32_at(r + 15)],
            }
        })
        .collect();
    Snap {
        tick,
        poses,
        players,
    }
}

/// What a client was sent: its texts and its snapshots (each pose carried forward to the next,
/// as the page keeps them: a snapshot has only what moved, D-25).
#[derive(Default)]
struct Heard {
    texts: Vec<Value>,
    snaps: Vec<Snap>,
    poses: HashMap<u16, [f32; 7]>,
}

/// A client: the socket read on a thread of its own, written from the test.
struct Page {
    ws: Arc<Mutex<tungstenite::WebSocket<TcpStream>>>,
    heard: Arc<Mutex<Heard>>,
    open: Arc<AtomicBool>,
    you: u32,
}

impl Page {
    /// Joined under `name` (in the address, as the page asks: D-157's second addition).
    fn join(at: SocketAddr, name: &str) -> Page {
        let stream = TcpStream::connect(at).unwrap();
        let req = format!("ws://{at}/ws?name={name}");
        let (ws, _) =
            tungstenite::client(req.as_str(), stream.try_clone().unwrap()).expect("the handshake");
        stream
            .set_read_timeout(Some(Duration::from_millis(20)))
            .unwrap();
        let ws = Arc::new(Mutex::new(ws));
        let heard = Arc::new(Mutex::new(Heard::default()));
        let open = Arc::new(AtomicBool::new(true));
        {
            let (ws, heard, open) = (ws.clone(), heard.clone(), open.clone());
            std::thread::spawn(move || {
                while open.load(Ordering::Relaxed) {
                    let m = ws.lock().unwrap().read();
                    match m {
                        Ok(Message::Text(t)) => {
                            if let Ok(v) = serde_json::from_str::<Value>(t.as_str()) {
                                heard.lock().unwrap().texts.push(v);
                            }
                        }
                        Ok(Message::Binary(b)) => {
                            let mut s = parse(&b);
                            let mut h = heard.lock().unwrap();
                            for (id, p) in &s.poses {
                                h.poses.insert(*id, *p);
                            }
                            s.poses = h.poses.clone();
                            h.snaps.push(s);
                        }
                        Ok(Message::Close(_)) => break,
                        Ok(_) => {}
                        Err(tungstenite::Error::Io(e))
                            if matches!(
                                e.kind(),
                                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                            ) => {}
                        Err(_) => break,
                    }
                    std::thread::yield_now();
                }
                open.store(false, Ordering::Relaxed);
            });
        }
        let mut p = Page {
            ws,
            heard,
            open,
            you: 0,
        };
        let welcome = p
            .wait(30.0, |h| {
                h.texts
                    .iter()
                    .find(|t| t["t"] == "welcome")
                    .map(|t| t["you"].as_u64().unwrap_or(0))
            })
            .expect("a welcome");
        p.you = welcome as u32;
        p
    }

    fn send(&self, v: Value) {
        let _ = self
            .ws
            .lock()
            .unwrap()
            .send(Message::Text(v.to_string().into()));
    }

    /// Until `f` says, `secs` at most (generous: each returns once it holds, and on a loaded machine
    /// the server runs well below real time).
    fn wait<T>(&self, secs: f32, f: impl Fn(&Heard) -> Option<T>) -> Option<T> {
        let t0 = Instant::now();
        while t0.elapsed().as_secs_f32() < secs {
            if let Some(v) = f(&self.heard.lock().unwrap()) {
                return Some(v);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }

    fn latest_tick(&self) -> u32 {
        self.heard
            .lock()
            .unwrap()
            .snaps
            .last()
            .map_or(0, |s| s.tick)
    }

    /// Player `id`'s record in the latest snapshot.
    fn rec(&self, id: u32) -> Option<Rec> {
        let h = self.heard.lock().unwrap();
        h.snaps
            .last()
            .and_then(|s| s.players.iter().find(|r| r.id == id).copied())
    }

    fn leave(self) {
        self.open.store(false, Ordering::Relaxed);
        let _ = self.ws.lock().unwrap().close(None);
        let _ = self.ws.lock().unwrap().flush();
    }
}

/// The latest names message a client has: names and colours by id.
fn names_of(h: &Heard) -> Option<(HashMap<u32, String>, HashMap<u32, String>)> {
    let m = h.texts.iter().rev().find(|t| t["t"] == "names")?;
    let read = |k: &str| {
        m[k].as_object()
            .map(|o| {
                o.iter()
                    .filter_map(|(id, v)| Some((id.parse().ok()?, v.as_str()?.to_string())))
                    .collect::<HashMap<u32, String>>()
            })
            .unwrap_or_default()
    };
    Some((read("names"), read("colours")))
}

/// Until the server has stepped `ticks` more, as `p` hears it.
fn ticks(p: &Page, n: u32) {
    let from = p.latest_tick();
    p.wait(120.0, |h| {
        h.snaps.last().filter(|s| s.tick >= from + n).map(|_| ())
    });
}

/// Player `id`'s record in every snapshot both clients were sent, by tick: the most they differ
/// (m, or infinite for a mode or vehicle that differs) and how many ticks they shared.
fn agree(a: &Page, b: &Page, id: u32, from: u32) -> (f32, usize) {
    let (ha, hb) = (a.heard.lock().unwrap(), b.heard.lock().unwrap());
    let by: HashMap<u32, Rec> = hb
        .snaps
        .iter()
        .filter(|s| s.tick >= from)
        .filter_map(|s| s.players.iter().find(|r| r.id == id).map(|r| (s.tick, *r)))
        .collect();
    let mut most = 0.0f32;
    let mut n = 0;
    for s in ha.snaps.iter().filter(|s| s.tick >= from) {
        let (Some(x), Some(y)) = (s.players.iter().find(|r| r.id == id), by.get(&s.tick)) else {
            continue;
        };
        n += 1;
        let d = if x.mode == y.mode && x.veh == y.veh {
            Vec3::from(x.feet).distance(Vec3::from(y.feet))
        } else {
            f32::INFINITY
        };
        most = most.max(d);
    }
    (most, n)
}

/// The index of player `id` in the game's list.
fn k_of(g: &Game, id: u32) -> usize {
    g.players
        .iter()
        .position(|p| p.id == id)
        .expect("in the game")
}

/// D-161: two clients on real sockets see each other join with their names and colours, walk,
/// drive and ride, buy a painted car, shoot and die and start again, and leave, all as the other
/// was sent it.
#[test]
fn two_players_see_each_other_through_the_sockets() {
    let server = Server::start();
    let a = Page::join(server.at, "Ann");
    let b = Page::join(server.at, "Bo");
    let (ia, ib) = (a.you, b.you);
    // ---- names and colours, told to both
    a.send(json!({"name": "Ann", "colour": "#ff5fb0"}));
    b.send(json!({"name": "Bo", "colour": "#e8731c"}));
    let told = |p: &Page| {
        p.wait(60.0, |h| {
            let (n, c) = names_of(h)?;
            (n.get(&ia).map(String::as_str) == Some("Ann")
                && n.get(&ib).map(String::as_str) == Some("Bo")
                && c.get(&ia).map(String::as_str) == Some("#ff5fb0")
                && c.get(&ib).map(String::as_str) == Some("#e8731c"))
            .then_some(())
        })
        .is_some()
    };
    let (a_told, b_told) = (told(&a), told(&b));
    // ---- each in the other's snapshots, and B's body (its parts, the page draws by `who`) sent to A
    let seen = a
        .wait(60.0, |h| {
            h.snaps
                .last()?
                .players
                .iter()
                .any(|r| r.id == ib)
                .then_some(())
        })
        .is_some()
        && b.wait(60.0, |h| {
            h.snaps
                .last()?
                .players
                .iter()
                .any(|r| r.id == ia)
                .then_some(())
        })
        .is_some();
    let b_parts: Vec<u16> = {
        let h = a.heard.lock().unwrap();
        h.texts
            .iter()
            .filter(|t| t["t"] == "objs")
            .flat_map(|t| t["add"].as_array().cloned().unwrap_or_default())
            .filter(|o| o["parts"][0]["c"]["who"] == ib)
            .filter_map(|o| o["id"].as_u64().map(|i| i as u16))
            .collect()
    };
    println!(
        "MP join: names told to A {a_told}, to B {b_told}; each in the other's snapshot {seen}; B's body sent to A as {} objects",
        b_parts.len()
    );
    assert!(a_told && b_told, "both told both names and colours");
    assert!(seen, "each in the other's snapshot");
    assert_eq!(b_parts.len(), h::PART_COUNT, "B's body sent to A");

    // ---- B walks a second and a half on open ground; A gets B's record as B does, B's body with it
    let at = Vec3::new(1000.0, 0.0, 0.0);
    server.run(move |g| {
        let (ka, kb) = (k_of(g, ia), k_of(g, ib));
        put(g, ka, at + Vec3::new(4.0, 0.0, 0.0));
        put(g, kb, at);
        Value::Null
    });
    ticks(&b, 30);
    let from = b.latest_tick();
    let start = b.rec(ib).expect("B in B's snapshot").feet;
    b.send(json!({"f": 1.0, "yaw": 0.0}));
    ticks(&b, 90);
    b.send(json!({"f": 0.0, "yaw": 0.0}));
    ticks(&b, 30);
    let end = b.rec(ib).expect("B").feet;
    let walked = Vec3::from(start).distance(Vec3::from(end));
    let (most, shared) = agree(&a, &b, ib, from);
    let pelvis = b_parts[0];
    let body_off = {
        let h = a.heard.lock().unwrap();
        let s = h.snaps.last().unwrap();
        let feet = s.players.iter().find(|r| r.id == ib).unwrap().feet;
        s.poses
            .get(&pelvis)
            .map(|p| Vec3::new(p[0] - feet[0], 0.0, p[2] - feet[2]).length())
    };
    println!(
        "MP walk: B walked {walked:.2} m; A and B were sent B's record at {shared} ticks, at most {most} m apart; B's pelvis {body_off:?} m across from B's feet in A's latest snapshot"
    );
    assert!(walked > 1.0, "B walked: {walked:.2} m");
    assert!(shared > 30 && most == 0.0, "the same record to both");
    assert!(body_off.is_some_and(|d| d < 0.5), "B's body where B is");

    // ---- A drives a sedan, B gets in beside A by E at its passenger door (E opens it, E again gets
    // in, D-172); both get the same car
    let car = server.run(move |g| {
        let (ka, kb) = (k_of(g, ia), k_of(g, ib));
        let slot = g.vehs.iter().position(|v| v.model == "sedan").expect("a sedan");
        let group = g.vehs[slot].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle("sedan", file, group, Vec3::new(1000.0, 0.0, -1400.0), 0.0, false, None)
            .unwrap();
        for _ in 0..60 {
            g.step();
        }
        g.enter_running(ka, slot).expect("A at the wheel");
        let car = Car::Jolt(slot);
        let (seat, rot) = g.passenger_seat(car).expect("a passenger seat");
        put(g, kb, seat + rot * Vec3::new(-1.2, 0.0, 0.0));
        for _ in 0..30 {
            g.step();
        }
        let door = g.door_at(car, Some(0));
        g.look_at(kb, door);
        let chassis = g.vehs[slot].by_body.get(&g.vehs[slot].built.chassis).copied();
        json!({"slot": slot, "chassis": chassis, "yaw": g.players[kb].input.yaw, "pitch": g.players[kb].input.pitch})
    });
    let slot = car["slot"].as_u64().unwrap() as u16;
    let chassis = car["chassis"].as_u64().expect("the chassis an object") as u16;
    b.send(json!({"yaw": car["yaw"], "pitch": car["pitch"], "act": 1}));
    ticks(&a, 30);
    b.send(json!({"yaw": car["yaw"], "pitch": car["pitch"], "act": 2}));
    let rode = a
        .wait(60.0, |h| {
            let s = h.snaps.last()?;
            let r = |id| s.players.iter().find(|r| r.id == id).copied();
            (r(ia)?.mode == 1 && r(ia)?.veh == slot && r(ib)?.mode == 4 && r(ib)?.veh == slot)
                .then_some(())
        })
        .is_some();
    // (B's own socket waited on too: its reader can be a snapshot or two behind A's)
    let b_rides = b
        .wait(60.0, |h| {
            let r = h
                .snaps
                .last()?
                .players
                .iter()
                .find(|r| r.id == ib)
                .copied()?;
            (r.mode == 4 && r.veh == slot).then_some(())
        })
        .is_some();
    let from = a.latest_tick();
    a.send(json!({"f": 1.0}));
    ticks(&a, 120);
    a.send(json!({"f": 0.0, "hb": true}));
    ticks(&a, 30);
    let (car_most, car_shared, car_moved, seat_off) = {
        let (ha, hb) = (a.heard.lock().unwrap(), b.heard.lock().unwrap());
        let by: HashMap<u32, [f32; 7]> = hb
            .snaps
            .iter()
            .filter(|s| s.tick >= from)
            .filter_map(|s| s.poses.get(&chassis).map(|p| (s.tick, *p)))
            .collect();
        let mut most = 0.0f32;
        let mut n = 0;
        let mut first = None;
        let mut last = None;
        let mut seat = 0.0f32;
        for s in ha.snaps.iter().filter(|s| s.tick >= from) {
            let Some(p) = s.poses.get(&chassis) else {
                continue;
            };
            first.get_or_insert(*p);
            last = Some(*p);
            if let Some(q) = by.get(&s.tick) {
                n += 1;
                most = most.max(
                    p.iter()
                        .zip(q)
                        .map(|(x, y)| (x - y).abs())
                        .fold(0.0, f32::max),
                );
            }
            // (B's eyes ride their seat's object, as the page's camera does)
            if let Some(e) = s
                .players
                .iter()
                .find(|r| r.id == ib)
                .and_then(|r| s.poses.get(&r.eye))
            {
                seat = seat.max(Vec3::new(e[0], e[1], e[2]).distance(Vec3::new(p[0], p[1], p[2])));
            } else {
                seat = f32::INFINITY;
            }
        }
        let moved = match (first, last) {
            (Some(f), Some(l)) => Vec3::new(f[0], f[1], f[2]).distance(Vec3::new(l[0], l[1], l[2])),
            _ => 0.0,
        };
        (most, n, moved, seat)
    };
    println!(
        "MP ride: A driving and B riding on A's {rode} and B's {b_rides}; the car went {car_moved:.2} m; its pose sent to both at {car_shared} ticks, at most {car_most} apart; B's seat (the object B's eyes ride) at most {seat_off:.2} m from the chassis"
    );
    assert!(rode && b_rides, "A drives, B rides, as both are sent it");
    assert!(car_moved > 3.0, "the car went {car_moved:.2} m");
    assert!(car_shared > 30 && car_most == 0.0, "the same car to both");
    assert!(seat_off < 2.0, "B rides with the car: {seat_off:.2} m");

    // ---- A buys a sedan in a paint at the dealership; B is sent its objects in that paint
    let paint = "#1f9f9a";
    let ordered = server.run(move |g| {
        let (ka, kb) = (k_of(g, ia), k_of(g, ib));
        g.exit_vehicle(ka);
        g.leave_shotgun(kb);
        let Some(d) = g.city.dealer.clone() else {
            return json!(false);
        };
        put(g, ka, Vec3::from(d.kiosk));
        json!(true)
    });
    ticks(&a, 10);
    let mark = b.heard.lock().unwrap().texts.len();
    a.send(json!({"order": "build", "model": "sedan", "paint": paint}));
    let painted = b.wait(60.0, |h| {
        let n = h.texts[mark..]
            .iter()
            .filter(|t| t["t"] == "objs")
            .flat_map(|t| t["add"].as_array().cloned().unwrap_or_default())
            .filter(|o| o.to_string().to_lowercase().contains(paint))
            .count();
        (n > 0).then_some(n)
    });
    println!("MP paint: at the dealership {ordered}; B sent {painted:?} objects in {paint}");
    assert!(
        ordered == json!(true) && painted.is_some(),
        "B sees A's paint"
    );

    // ---- A shoots B in the chest with a pistol: both are sent B dead, then B starting again
    let aim = server.run(move |g| {
        let (ka, kb) = (k_of(g, ia), k_of(g, ib));
        put(g, kb, at);
        put(g, ka, at + Vec3::new(0.0, 0.0, 6.0));
        g.players[ka].gun = Some(guns::Gun::full(guns::Kind::Pistol));
        g.players[ka].slot = 1;
        for _ in 0..30 {
            g.step();
        }
        let feet = |g: &Game, k: usize| {
            g.players[k]
                .character
                .and_then(|c| g.world.character(c).ok())
                .map(|c| Vec3::from(c.position()))
                .unwrap()
        };
        // (the chest as drawn, from B's pose: the one everyone is sent, D-27)
        let chest = g.players[kb]
            .stride
            .pose
            .as_ref()
            .and_then(|q| q.get(h::CHEST).map(|p| p.0))
            .unwrap_or(feet(g, kb) + Vec3::Y * 1.3);
        let (eye, _) = g.look_of(ka).expect("A's eyes");
        let d = chest - eye;
        let (yaw, pitch) = ((-d.x).atan2(-d.z), d.y.atan2(d.with_y(0.0).length()));
        json!([yaw, pitch])
    });
    let (yaw, pitch) = (aim[0].as_f64().unwrap(), aim[1].as_f64().unwrap());
    let mark_a = a.heard.lock().unwrap().texts.len();
    a.send(json!({"yaw": yaw, "pitch": pitch, "slot": 1, "aim": true}));
    ticks(&a, 20);
    a.send(json!({"yaw": yaw, "pitch": pitch, "slot": 1, "aim": true, "clicks": 1, "aimed": [yaw, pitch]}));
    let dead_to = |p: &Page| {
        p.wait(60.0, |h| {
            h.snaps
                .last()?
                .players
                .iter()
                .any(|r| r.id == ib && r.mode == 3)
                .then_some(())
        })
        .is_some()
    };
    let (dead_a, dead_b) = (dead_to(&a), dead_to(&b));
    let struck = a.heard.lock().unwrap().texts[mark_a..]
        .iter()
        .filter(|t| t["t"] == "objs")
        .flat_map(|t| t["ev"].as_array().cloned().unwrap_or_default())
        .find(|e| e["k"] == "strike" && e["player"] == ib)
        .map(|e| e["zone"].clone());
    let back = a
        .wait(120.0, |h| {
            h.snaps
                .last()?
                .players
                .iter()
                .any(|r| r.id == ib && r.mode == 0)
                .then_some(())
        })
        .is_some();
    let back_b = b
        .wait(60.0, |h| {
            let r = h
                .snaps
                .last()?
                .players
                .iter()
                .find(|r| r.id == ib)
                .copied()?;
            (r.mode == 0).then_some(())
        })
        .is_some();
    println!(
        "MP shot: A's page told of the strike in {struck:?}; B dead on A's {dead_a} and B's {dead_b}; on foot again on A's {back} and B's {back_b}"
    );
    assert!(struck.is_some(), "A told of the strike");
    assert!(dead_a && dead_b, "both sent B dead");
    assert!(back && back_b, "both sent B on foot again");

    // ---- B leaves: A is told (the names without B, B's body taken away, B out of the snapshot)
    let mark_a = a.heard.lock().unwrap().texts.len();
    b.leave();
    let gone = a
        .wait(60.0, |h| {
            let (n, _) = names_of(h)?;
            let removed: Vec<u64> = h.texts[mark_a..]
                .iter()
                .filter(|t| t["t"] == "objs")
                .flat_map(|t| t["remove"].as_array().cloned().unwrap_or_default())
                .filter_map(|v| v.as_u64())
                .collect();
            let body_gone = b_parts.iter().all(|&p| removed.contains(&(p as u64)));
            let out = !h.snaps.last()?.players.iter().any(|r| r.id == ib);
            (!n.contains_key(&ib) && body_gone && out).then_some(())
        })
        .is_some();
    println!("MP leave: A told B left (names, body, snapshot) {gone}");
    assert!(gone, "A sees B go");
    a.leave();
}
