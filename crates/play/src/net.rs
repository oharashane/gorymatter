//! The network's limits (D-159; the owner, 2026-11-11: "yes let's allow visitors on public site
//! to change (still need an invite key) but do a review for any potential security or denial of
//! service vulnerabilities we're might have from doing that, or already have").
//!
//! Everything a connection can make the server do is bounded here, so that one visitor (or a
//! script with the invite word) cannot stop the step, grow the server's memory or crowd the family
//! out:
//!
//! - **Who a connection is** (`Client`), as the court house knows it (`court::client_of`, D-146's
//!   addition): a tailnet device by the router's stamp (D-75), else a visitor by the address
//!   Cloudflare saw (`CF-Connecting-IP`, which the router's public listener passes on, the tunnel
//!   on this machine the one thing that reaches it, and which the router takes out of anything
//!   that comes in another way); an IPv6 address by its /64, one household's whole block; anything
//!   else is this machine ("local"). A key in memory only, never written or printed.
//! - **Who gets in** (`Admit`): at most `CONNS_MOST` connections at once (pages, the lab, the
//!   sockets), `PLAYERS_MOST` players, `PER_CLIENT_MOST` from one address, and `JOINS_BURST`
//!   joins from one address then one every `JOIN_EVERY`; one refused is told why (`bye`).
//! - **What a page may send** (`Session`): at most `WS_MOST` a message; its input kept as the
//!   latest only (`Pipe::input`, read by the game once a tick, never a command each), a name, an
//!   order (a terminal's or a console's), a report, a court house change (at the court house's
//!   own gap) and anything else (a cab's pick) each from a bucket of its own, every message from
//!   one more (`MSGS_RATE`, a flood ends the connection); nothing heard but the same input for
//!   `IDLE` ends it too.
//! - **What a page is sent** (`Outbox`): a queue per player counted in bytes; past `QUEUE_SOFT`
//!   its snapshots are dropped (the next carries what moved, the rolling refresh the rest within
//!   2 s, D-25), past `QUEUE_MOST`, or behind for `BEHIND_MOST`, the connection is ended. The
//!   welcome is not counted (it is one message, sent first). A write waits `SEND_WAIT` at most.
//! - **The game's commands** go through a bounded channel (`CMDS_MOST`, a command dropped when
//!   it is full, a leave never) that the loop drains for `DRAIN_MS` a tick at most.

use std::collections::HashMap;
use std::net::{IpAddr, Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{Cmd, Input, Out};

/// Connections open at once, of every kind (pages, the lab's requests, the sockets): one more is
/// closed as it comes. The family is a handful of players and a lab page or two.
pub(crate) const CONNS_MOST: usize = 192;
/// Players at once, and from one address (a household behind one router: the owner said his
/// kids join for multiplayer).
pub(crate) const PLAYERS_MOST: usize = 24;
pub(crate) const PER_CLIENT_MOST: usize = 8;
/// Joins from one address: this many at once, then one every `JOIN_EVERY` (a page reloaded every
/// 5 s is let in each time).
pub(crate) const JOINS_BURST: f64 = 8.0;
pub(crate) const JOIN_EVERY: Duration = Duration::from_secs(5);
/// Commands waiting for the game at most (a join, a name, an order, a lab request: input never
/// waits here). One sent when it is full is dropped; a leave waits for room.
pub(crate) const CMDS_MOST: usize = 4096;
/// The game takes commands for this long a tick at most (the rest wait for the next).
pub(crate) const DRAIN_MS: u64 = 4;
/// A player's queue: snapshots dropped past `QUEUE_SOFT` bytes waiting, the connection ended
/// past `QUEUE_MOST` or after `BEHIND_MOST` past the soft mark. A page takes 225 to 307 kB a
/// second of snapshots (measured on this build's town, one player): 2 MiB is seven seconds of
/// them.
pub(crate) const QUEUE_SOFT: usize = 2 << 20;
pub(crate) const QUEUE_MOST: usize = 16 << 20;
pub(crate) const BEHIND_MOST: Duration = Duration::from_secs(2);
/// A write to a page's socket waits this long at most (its peer is the router, whose own buffers
/// take a stalled page's few seconds first).
pub(crate) const SEND_WAIT: Duration = Duration::from_secs(5);
/// How often a socket's reader wakes with nothing heard, to look at the clock.
const READ_WAKE: Duration = Duration::from_secs(1);
/// Nothing heard from a page but the same input for this long, and it is let go.
pub(crate) const IDLE: Duration = Duration::from_secs(15 * 60);
/// Every message from one page: `MSGS_BURST` at once, `MSGS_RATE` a second after (the page sends
/// its input 30 times a second); past it the connection ends.
const MSGS_BURST: f64 = 240.0;
const MSGS_RATE: f64 = 120.0;
/// A page's name (the game takes one every `NAME_GAP` ticks and keeps the latest, `set_name`),
/// its orders at a terminal, its reports and anything else: burst, then a second each.
const NAME_BUCKET: (f64, f64) = (4.0, 1.0);
const ORDER_BUCKET: (f64, f64) = (2.0, 0.5);
const REPORT_BUCKET: (f64, f64) = (3.0, 0.1);
const OTHER_BUCKET: (f64, f64) = (5.0, 1.0);
/// The herd's orders from command mode (D-211): a click each, a few a second at most.
const HERD_BUCKET: (f64, f64) = (8.0, 4.0);
/// Dark magic's words (D-203): two, then one every 5 s (the game's own gap is `DARK_GAP`).
const DARK_BUCKET: (f64, f64) = (2.0, 0.2);
/// Orders to hacked robots from command mode (D-212): a click each, a few a second at most.
const HACK_BUCKET: (f64, f64) = (8.0, 4.0);
/// A court house change: one every `court::MESSAGE_GAP_MS` (D-146's addition's own gap, kept as
/// the court house set it, as a bucket of one).
const COURT_BUCKET: (f64, f64) = (1.0, 1000.0 / crate::court::MESSAGE_GAP_MS as f64);
/// The lab's stats and settings are made by the game at most once a second for every reader.
pub(crate) const LAB_FRESH: Duration = Duration::from_secs(1);

// ---------------------------------------------------------------- buckets

/// A token bucket: `burst` at most, `rate` a second back.
#[derive(Clone, Debug)]
pub(crate) struct Bucket {
    tokens: f64,
    burst: f64,
    rate: f64,
    last: Instant,
}

impl Bucket {
    pub(crate) fn new(burst: f64, rate: f64) -> Bucket {
        Bucket {
            tokens: burst,
            burst,
            rate,
            last: Instant::now(),
        }
    }

    fn refill(&mut self, now: Instant) {
        let dt = now.saturating_duration_since(self.last).as_secs_f64();
        self.tokens = (self.tokens + dt * self.rate).min(self.burst);
        self.last = now;
    }

    /// One taken if there is one.
    pub(crate) fn take(&mut self, now: Instant) -> bool {
        self.refill(now);
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }

    /// Full again (nothing owed): a client's entry can be forgotten.
    fn full(&mut self, now: Instant) -> bool {
        self.refill(now);
        self.tokens >= self.burst
    }
}

// ---------------------------------------------------------------- who a connection is

/// The header a visitor's address comes in (Cloudflare's, passed on by the router's public
/// listener; D-159).
pub(crate) const CLIENT: &str = "cf-connecting-ip";

/// Who a connection is, for its limits: a public visitor's address (a v6 one by its /64), a
/// tailnet device's, or this machine. Never written or printed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Client {
    Public(String),
    Tailnet(String),
    Local,
}

/// An address as a key: an IPv6 one by its /64 (one household's whole block).
pub(crate) fn key_of(ip: IpAddr) -> String {
    match ip.to_canonical() {
        IpAddr::V4(a) => a.to_string(),
        IpAddr::V6(a) => {
            let s = a.segments();
            format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
        }
    }
}

impl Client {
    /// From a request's head: the tailnet stamp, else the address Cloudflare saw (one, an
    /// address), else this machine (the court house's order, `court::client_of`).
    pub(crate) fn of(head: Option<&super::settings::Head>) -> Client {
        let Some(h) = head else {
            return Client::Local;
        };
        if let Some(ip) = h.stamped() {
            return Client::Tailnet(key_of(ip));
        }
        let mut named = h.headers.iter().filter(|(n, _)| n == CLIENT);
        match (named.next(), named.next()) {
            (Some((_, v)), None) => match v.parse::<IpAddr>() {
                Ok(ip) => Client::Public(key_of(ip)),
                Err(_) => Client::Local,
            },
            _ => Client::Local,
        }
    }

    /// The key a report's rate is kept by (D-76's senders), if it is anyone's but this machine's.
    pub(crate) fn rate_key(&self) -> Option<String> {
        match self {
            Client::Public(k) => Some(format!("ip {k}")),
            Client::Tailnet(k) => Some(format!("tailnet {k}")),
            Client::Local => None,
        }
    }
}

// ---------------------------------------------------------------- who gets in

/// One client's sessions open and its joins.
struct Seen {
    sessions: usize,
    joins: Bucket,
}

#[derive(Default)]
struct Counts {
    sessions: usize,
    by: HashMap<Client, Seen>,
}

/// The connections and players open now, and each client's joins (D-159).
#[derive(Default)]
pub(crate) struct Admit {
    conns: AtomicUsize,
    counts: Mutex<Counts>,
    /// The limits (the constants; a test's own).
    pub(crate) most: Most,
}

/// The limits an `Admit` keeps.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Most {
    pub(crate) conns: usize,
    pub(crate) players: usize,
    pub(crate) per_client: usize,
    pub(crate) joins_burst: f64,
    pub(crate) join_every: Duration,
}

impl Default for Most {
    fn default() -> Self {
        Most {
            conns: CONNS_MOST,
            players: PLAYERS_MOST,
            per_client: PER_CLIENT_MOST,
            joins_burst: JOINS_BURST,
            join_every: JOIN_EVERY,
        }
    }
}

/// A connection counted while it is open.
pub(crate) struct Conn(Arc<Admit>);

impl Drop for Conn {
    fn drop(&mut self) {
        self.0.conns.fetch_sub(1, Ordering::Relaxed);
    }
}

/// A player's place, held while their session lasts.
pub(crate) struct Seat {
    admit: Arc<Admit>,
    client: Client,
}

impl Drop for Seat {
    fn drop(&mut self) {
        let mut c = self.admit.counts.lock().unwrap_or_else(|e| e.into_inner());
        c.sessions = c.sessions.saturating_sub(1);
        if let Some(s) = c.by.get_mut(&self.client) {
            s.sessions = s.sessions.saturating_sub(1);
        }
    }
}

/// Why a join was refused: the word beside the page's dot, and what it says.
pub(crate) type Refusal = (&'static str, String);

impl Admit {
    pub(crate) fn new(most: Most) -> Arc<Admit> {
        Arc::new(Admit {
            most,
            ..Admit::default()
        })
    }

    /// One more connection, if there is room.
    pub(crate) fn conn(self: &Arc<Self>) -> Option<Conn> {
        let n = self.conns.fetch_add(1, Ordering::Relaxed);
        let c = Conn(self.clone());
        (n < self.most.conns).then_some(c)
    }

    #[cfg(test)]
    pub(crate) fn conns(&self) -> usize {
        self.conns.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn sessions(&self) -> usize {
        self.counts
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .sessions
    }

    /// A player's place for `client`, or why not: the game full, too many from there, or joining
    /// too often from there. This machine's own are held only to the game's size.
    pub(crate) fn seat(self: &Arc<Self>, client: &Client, now: Instant) -> Result<Seat, Refusal> {
        let m = self.most;
        let mut c = self.counts.lock().unwrap_or_else(|e| e.into_inner());
        if c.sessions >= m.players {
            return Err((
                "full",
                format!(
                    "The game is full ({} players): try again in a while.",
                    m.players
                ),
            ));
        }
        if c.by.len() > 1024 {
            c.by.retain(|_, s| s.sessions > 0 || !s.joins.full(now));
        }
        let local = *client == Client::Local;
        let rate = 1.0 / m.join_every.as_secs_f64().max(1e-3);
        let s = c.by.entry(client.clone()).or_insert_with(|| Seen {
            sessions: 0,
            joins: Bucket::new(m.joins_burst, rate),
        });
        if !local && s.sessions >= m.per_client {
            return Err((
                "full",
                format!(
                    "{} players are in from where you are, the most there may be.",
                    m.per_client
                ),
            ));
        }
        if !local && !s.joins.take(now) {
            return Err((
                "too soon",
                "Joining too often from where you are: wait a few seconds and reload.".into(),
            ));
        }
        s.sessions += 1;
        c.sessions += 1;
        Ok(Seat {
            admit: self.clone(),
            client: client.clone(),
        })
    }
}

// ---------------------------------------------------------------- what a page is sent

impl Out {
    pub(crate) fn len(&self) -> usize {
        match self {
            Out::Text(s) => s.len(),
            Out::Bin(b) => b.len(),
        }
    }
}

/// What a player's queue and its socket share: the bytes waiting (the welcome not counted),
/// whether the welcome is still on its way, since when it has been behind, whether it is over,
/// the latest input the page sent, and the socket (to end it at once).
#[derive(Default)]
pub(crate) struct Pipe {
    queued: AtomicUsize,
    welcome: AtomicBool,
    started: AtomicBool,
    closed: AtomicBool,
    behind: Mutex<Option<Instant>>,
    input: Mutex<Option<Input>>,
    socket: Mutex<Option<TcpStream>>,
    /// Snapshots dropped and why the connection ended (for the tests and the log).
    pub(crate) dropped: AtomicUsize,
    why: Mutex<Option<&'static str>>,
}

impl Pipe {
    /// Over: told why, its socket ended both ways so its reader and writer wake.
    pub(crate) fn close(&self, why: &'static str) {
        if !self.closed.swap(true, Ordering::AcqRel) {
            *self.why.lock().unwrap_or_else(|e| e.into_inner()) = Some(why);
        }
        if let Some(s) = self
            .socket
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            let _ = s.shutdown(Shutdown::Both);
        }
    }

    pub(crate) fn closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    pub(crate) fn why(&self) -> Option<&'static str> {
        *self.why.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn queued(&self) -> usize {
        self.queued.load(Ordering::Acquire)
    }

    /// The latest input the page sent, once.
    pub(crate) fn take_input(&self) -> Option<Input> {
        self.input.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    fn put_input(&self, i: Input) {
        *self.input.lock().unwrap_or_else(|e| e.into_inner()) = Some(i);
    }
}

/// A player's way to their page (D-159): what the game sends goes on an unbounded channel to
/// the socket's writer, counted in bytes against `QUEUE_SOFT` and `QUEUE_MOST`.
pub(crate) struct Outbox {
    tx: Sender<Out>,
    pub(crate) pipe: Arc<Pipe>,
}

impl From<Sender<Out>> for Outbox {
    /// A queue with nothing at its far end but the receiver (the tests' players). A test that
    /// reads nothing drops its receiver: what is sent then goes nowhere, and the game does not care.
    /// A receiver forgotten (`mem::forget`, as 255 tests had it) kept every message ever queued, up
    /// to `QUEUE_SOFT` of snapshots and `QUEUE_MOST` of the rest a player, for the life of the
    /// suite (softcar2-on, 2026-11-27).
    fn from(tx: Sender<Out>) -> Outbox {
        Outbox {
            tx,
            pipe: Arc::new(Pipe::default()),
        }
    }
}

impl Outbox {
    /// A message that must arrive (the welcome, the objects and events, anything said): queued
    /// unless the queue is past `QUEUE_MOST` or behind too long, which ends the connection.
    pub(crate) fn send(&self, o: Out) -> Result<(), Out> {
        self.put(o, false)
    }

    /// A snapshot: dropped past `QUEUE_SOFT` (the next one carries what moved).
    pub(crate) fn offer(&self, o: Out) -> Result<(), Out> {
        self.put(o, true)
    }

    fn put(&self, o: Out, droppable: bool) -> Result<(), Out> {
        let p = &self.pipe;
        if p.closed() {
            return Err(o);
        }
        // (the first message is the welcome: not counted, and nothing is behind until it is sent)
        if !p.started.swap(true, Ordering::AcqRel) {
            p.welcome.store(true, Ordering::Release);
            return self.tx.send(o).map_err(|e| e.0);
        }
        let n = o.len();
        let q = p.queued();
        let now = Instant::now();
        {
            // (behind: what is waiting and this past the soft mark, a snapshot dropped for it)
            let mut behind = p.behind.lock().unwrap_or_else(|e| e.into_inner());
            if q + n <= QUEUE_SOFT || p.welcome.load(Ordering::Acquire) {
                *behind = None;
            } else if behind.get_or_insert(now).elapsed() > BEHIND_MOST {
                drop(behind);
                p.close("behind");
                return Err(o);
            }
        }
        if droppable && q + n > QUEUE_SOFT {
            p.dropped.fetch_add(1, Ordering::Relaxed);
            return Ok(());
        }
        if q + n > QUEUE_MOST {
            p.close("too much waiting");
            return Err(o);
        }
        p.queued.fetch_add(n, Ordering::AcqRel);
        self.tx.send(o).map_err(|e| {
            p.queued.fetch_sub(n, Ordering::AcqRel);
            e.0
        })
    }

    /// The latest input its page sent, once (the game reads it each tick).
    pub(crate) fn take_input(&self) -> Option<Input> {
        self.pipe.take_input()
    }
}

/// The socket's writer: each message as it comes, the bytes it took off the count, until the
/// player is gone or the pipe is closed; then the socket ended both ways.
fn write_all(
    mut ws: tungstenite::WebSocket<TcpStream>,
    rx: Receiver<Out>,
    pipe: Arc<Pipe>,
    raw: TcpStream,
) {
    let mut first = true;
    loop {
        let o = match rx.recv_timeout(READ_WAKE) {
            Ok(o) => o,
            Err(RecvTimeoutError::Timeout) if !pipe.closed() => continue,
            Err(_) => break,
        };
        if pipe.closed() {
            break;
        }
        let n = o.len();
        let sent = match o {
            Out::Text(s) => ws.send(tungstenite::Message::Text(s.into())),
            Out::Bin(b) => ws.send(tungstenite::Message::Binary(b.into())),
        };
        if first {
            first = false;
            pipe.welcome.store(false, Ordering::Release);
        } else {
            pipe.queued.fetch_sub(n, Ordering::AcqRel);
        }
        match sent {
            Ok(()) => {}
            // (a write that waited `SEND_WAIT`: the page is not reading)
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                pipe.close("not taking what it is sent");
                break;
            }
            Err(_) => break,
        }
    }
    pipe.close("gone");
    let _ = raw.shutdown(Shutdown::Both);
}

// ---------------------------------------------------------------- what a page may send

/// The kinds of message a page sends, each with its own bucket.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    Name,
    /// An order at a terminal or a console.
    Order,
    Report,
    Court,
    /// Anything else (a cab's pick).
    Other,
    /// Dark magic's words (D-203).
    Dark,
    /// The herd's orders (D-211).
    Herd,
    /// Orders to hacked robots (D-212).
    Hack,
}

/// What the connections share: the game's commands, who is in, the lab's answers made once a
/// second, and the world's file (D-159).
#[derive(Clone)]
pub(crate) struct Lines {
    pub(crate) cmds: SyncSender<Cmd>,
    pub(crate) admit: Arc<Admit>,
    pub(crate) lab: Arc<LabCache>,
    pub(crate) world: Arc<World>,
    /// How long a page may send nothing new (`IDLE`; a test's own).
    pub(crate) idle: Duration,
}

impl Lines {
    pub(crate) fn new(cmds: SyncSender<Cmd>) -> Lines {
        Lines {
            cmds,
            admit: Admit::new(Most::default()),
            lab: Arc::new(LabCache::default()),
            world: Arc::new(World::default()),
            idle: IDLE,
        }
    }
}

/// A page's socket, its reader on this thread and its writer on another (D-159).
pub(crate) struct Session {
    pub(crate) id: u32,
    ws: tungstenite::WebSocket<TcpStream>,
    pipe: Arc<Pipe>,
    /// The player's queue as the game has it, for the reader's own word to the page (`bye`).
    out: Outbox,
    cmds: SyncSender<Cmd>,
    writer: Option<std::thread::JoinHandle<()>>,
    seat: Option<Seat>,
    last: String,
    heard: Instant,
    idle: Duration,
    all: Bucket,
    buckets: [Bucket; 8],
}

/// The `name` in a query string (`name=Ann&x=1`), its `%XX` and `+` undone; at most
/// `NAME_QUERY_MOST` bytes of it read, so a long one costs nothing; empty if there is none.
pub(crate) fn name_in_query(q: &str) -> String {
    let Some(raw) = q.split('&').find_map(|kv| kv.strip_prefix("name=")) else {
        return String::new();
    };
    let raw = &raw.as_bytes()[..raw.len().min(NAME_QUERY_MOST)];
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        match raw[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < raw.len() => {
                let hex = std::str::from_utf8(&raw[i + 1..i + 3]).ok();
                match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(b) => {
                        out.push(b);
                        i += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The most of a query's name read (bytes: sixteen characters of four bytes each, `%`-escaped).
const NAME_QUERY_MOST: usize = 16 * 4 * 3;

/// A page told why it is let go (`{"t": "bye"}`: the word beside its dot, and what it says).
fn bye(word: &str, why: &str) -> tungstenite::Message {
    tungstenite::Message::Text(
        json!({"t": "bye", "word": word, "why": why})
            .to_string()
            .into(),
    )
}

/// A socket refused after its handshake: told why, closed.
fn refuse(mut ws: tungstenite::WebSocket<TcpStream>, word: &str, why: &str) {
    let _ = ws.get_ref().set_write_timeout(Some(SEND_WAIT));
    let _ = ws.send(bye(word, why));
    let _ = ws.close(None);
    let _ = ws.flush();
}

impl Session {
    /// The handshake, a place in the game (`Admit::seat`), the join, and the writer started; none
    /// if any of it fails (a refused page is told why).
    pub(crate) fn open(
        stream: TcpStream,
        config: tungstenite::protocol::WebSocketConfig,
        lines: &Lines,
        client: &Client,
    ) -> Option<Session> {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = stream.set_write_timeout(Some(SEND_WAIT));
        let raw = stream.try_clone().ok()?;
        // (the name the page asks to play under, from the address's query: `/ws?name=...`)
        let mut asked = String::new();
        let ws = tungstenite::accept_hdr_with_config(
            stream,
            |req: &tungstenite::handshake::server::Request,
             res: tungstenite::handshake::server::Response| {
                asked = name_in_query(req.uri().query().unwrap_or(""));
                Ok(res)
            },
            Some(config),
        )
        .ok()?;
        let seat = match lines.admit.seat(client, Instant::now()) {
            Ok(s) => s,
            Err((word, why)) => {
                refuse(ws, word, &why);
                return None;
            }
        };
        // (no one plays without a name, D-157's second addition; the owner: "it should just expect
        // you to add a name to play": refused after the seat is taken, so a page trying again
        // and again without one counts against the joins as any other does, D-159)
        let Some(name) = crate::clean_name(&asked) else {
            // (its place given back before it is told: told first, a page that tried again at
            // once found the place still held, "full" where "name" was due, D-161's suite)
            drop(seat);
            refuse(ws, "name", "Type your name to play.");
            return None;
        };
        let (tx, rx) = mpsc::channel::<Out>();
        let pipe = Arc::new(Pipe::default());
        *pipe.socket.lock().unwrap_or_else(|e| e.into_inner()) = raw.try_clone().ok();
        let outbox = Outbox {
            tx: tx.clone(),
            pipe: pipe.clone(),
        };
        let out = Outbox {
            tx,
            pipe: pipe.clone(),
        };
        let (rtx, rrx) = mpsc::channel();
        match lines.cmds.try_send(Cmd::Join {
            tx: outbox,
            name,
            reply: rtx,
        }) {
            Ok(()) => {}
            Err(_) => {
                refuse(ws, "busy", "The server is busy: reload in a moment.");
                return None;
            }
        }
        let Ok(id) = rrx.recv_timeout(Duration::from_secs(20)) else {
            pipe.close("never joined");
            return None;
        };
        let _ = raw.set_read_timeout(Some(READ_WAKE));
        let writer_ws = tungstenite::WebSocket::from_raw_socket(
            raw.try_clone().ok()?,
            tungstenite::protocol::Role::Server,
            Some(config),
        );
        let writer = {
            let pipe = pipe.clone();
            std::thread::Builder::new()
                .name(format!("send {id}"))
                .spawn(move || write_all(writer_ws, rx, pipe, raw))
                .ok()
        };
        let b = |(burst, rate): (f64, f64)| Bucket::new(burst, rate);
        Some(Session {
            id,
            ws,
            pipe,
            out,
            cmds: lines.cmds.clone(),
            writer,
            seat: Some(seat),
            last: String::new(),
            heard: Instant::now(),
            idle: lines.idle,
            all: Bucket::new(MSGS_BURST, MSGS_RATE),
            buckets: [
                b(NAME_BUCKET),
                b(ORDER_BUCKET),
                b(REPORT_BUCKET),
                b(COURT_BUCKET),
                b(OTHER_BUCKET),
                b(DARK_BUCKET),
                b(HERD_BUCKET),
                b(HACK_BUCKET),
            ],
        })
    }

    /// The next text the page sends; none once it is over: closed, gone, flooding, idle for
    /// `IDLE`, or its queue ended by the game.
    pub(crate) fn next_text(&mut self) -> Option<String> {
        loop {
            if self.pipe.closed() {
                return None;
            }
            if self.heard.elapsed() > self.idle {
                // (told through the writer, then let go)
                let why = format!(
                    "Nothing from you for {} minutes: reload to rejoin.",
                    self.idle.as_secs().div_ceil(60)
                );
                self.tell_and_close("idle", &why, "idle");
                return None;
            }
            match self.ws.read() {
                Ok(tungstenite::Message::Text(t)) => {
                    let now = Instant::now();
                    if !self.all.take(now) {
                        self.pipe.close("too many messages");
                        return None;
                    }
                    // (the same input over and over is a page left alone)
                    if t.as_str() != self.last {
                        self.heard = now;
                        self.last = t.as_str().to_string();
                    }
                    return Some(t.as_str().to_string());
                }
                Ok(tungstenite::Message::Close(_)) => return None,
                Ok(_) => {
                    if !self.all.take(Instant::now()) {
                        self.pipe.close("too many messages");
                        return None;
                    }
                }
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(_) => return None,
            }
        }
    }

    /// Says why on the page's socket (after what is already on its way), then ends it.
    fn tell_and_close(&mut self, word: &str, why: &str, reason: &'static str) {
        // (the writer owns the socket's sending: the bye goes through the queue, and the pipe is
        // closed once it has gone, or after two seconds)
        let msg = json!({"t": "bye", "word": word, "why": why}).to_string();
        if self.out.send(Out::Text(msg)).is_ok() {
            let until = Instant::now() + Duration::from_secs(2);
            while Instant::now() < until && self.pipe.queued() > 0 && !self.pipe.closed() {
                std::thread::sleep(Duration::from_millis(20));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.pipe.close(reason);
    }

    /// Whether a message of `kind` may go to the game now (its bucket).
    pub(crate) fn allow(&mut self, kind: Kind) -> bool {
        let i = match kind {
            Kind::Name => 0,
            Kind::Order => 1,
            Kind::Report => 2,
            Kind::Court => 3,
            Kind::Other => 4,
            Kind::Dark => 5,
            Kind::Herd => 6,
            Kind::Hack => 7,
        };
        self.buckets[i].take(Instant::now())
    }

    /// A command for the game, dropped if the game has too many waiting.
    pub(crate) fn send(&self, cmd: Cmd) {
        // (dropped when full: the game is behind, and this page asked more than it can take)
        let _ = self.cmds.try_send(cmd);
    }

    /// The page's input: kept as the latest, read by the game once a tick.
    pub(crate) fn input(&self, i: Input) {
        self.pipe.put_input(i);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // (its place free before the game hears it left)
        self.seat.take();
        self.pipe.close("left");
        if let Some(why) = self.pipe.why().filter(|w| !matches!(*w, "left" | "gone")) {
            println!("play: player {} let go ({why})", self.id);
        }
        // (the leave waits for room: a player never stays in the game after their page)
        let _ = self.cmds.send(Cmd::Leave { id: self.id });
        if let Some(w) = self.writer.take() {
            let _ = w.join();
        }
    }
}

// ---------------------------------------------------------------- the lab's answers

/// The lab's stats and settings as the game last made them, for every reader within
/// `LAB_FRESH` (D-159: each read went to the game's thread).
#[derive(Default)]
pub(crate) struct LabCache {
    stats: Mutex<Option<(Instant, Value)>>,
    settings: Mutex<Option<(Instant, Value)>>,
}

/// Which of the lab's answers.
#[derive(Clone, Copy)]
pub(crate) enum LabRead {
    Stats,
    Settings,
}

impl LabCache {
    fn slot(&self, which: LabRead) -> &Mutex<Option<(Instant, Value)>> {
        match which {
            LabRead::Stats => &self.stats,
            LabRead::Settings => &self.settings,
        }
    }

    /// The answer made within `LAB_FRESH`, else `make`'s (one reader asks the game; the others
    /// wait for it and share it).
    pub(crate) fn get(
        &self,
        which: LabRead,
        make: impl FnOnce() -> Option<Value>,
    ) -> Option<Value> {
        let mut slot = self.slot(which).lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, v)) = slot.as_ref()
            && at.elapsed() < LAB_FRESH
        {
            return Some(v.clone());
        }
        let v = make()?;
        *slot = Some((Instant::now(), v.clone()));
        Some(v)
    }

    /// A change's answer is the newest there is.
    pub(crate) fn put(&self, which: LabRead, v: &Value) {
        *self.slot(which).lock().unwrap_or_else(|e| e.into_inner()) =
            Some((Instant::now(), v.clone()));
    }
}

// ---------------------------------------------------------------- the world's file

/// The parts of the welcome that never change while a world runs (the town and the meshes
/// known when it began, 7 of its 8.4 MB), made once and kept gzipped for a page to fetch at
/// `/world/<key>.json` (D-159): the browser keeps it across reloads, and a join costs the game
/// and the line only what changes.
#[derive(Default)]
pub(crate) struct World {
    file: Mutex<Option<WorldFile>>,
}

pub(crate) struct WorldFile {
    pub(crate) key: String,
    /// The JSON as it is, until it is gzipped.
    plain: Option<Arc<String>>,
    gz: Option<Arc<Vec<u8>>>,
}

/// FNV-1a over the bytes, as 16 hex digits: the file's name changes when the world does.
pub(crate) fn fnv(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

impl World {
    /// The world's file, its key returned; gzipped on another thread.
    pub(crate) fn set(self: &Arc<Self>, json: String) -> String {
        let key = fnv(json.as_bytes());
        self.set_keyed(key.clone(), json);
        key
    }

    /// The world's file under a key made already (`fnv` of it, made off the game's thread: the
    /// town re-made, D-176); gzipped on another thread.
    pub(crate) fn set_keyed(self: &Arc<Self>, key: String, json: String) {
        *self.file.lock().unwrap_or_else(|e| e.into_inner()) = Some(WorldFile {
            key: key.clone(),
            plain: Some(Arc::new(json)),
            gz: None,
        });
        let me = self.clone();
        std::thread::spawn(move || {
            let _ = me.gz();
        });
    }

    /// The file gzipped, if `key` is the world's (made now if it is not yet).
    pub(crate) fn gz_of(&self, key: &str) -> Option<Arc<Vec<u8>>> {
        let f = self.file.lock().unwrap_or_else(|e| e.into_inner());
        if f.as_ref().is_none_or(|f| f.key != key) {
            return None;
        }
        drop(f);
        self.gz()
    }

    fn gz(&self) -> Option<Arc<Vec<u8>>> {
        let mut f = self.file.lock().unwrap_or_else(|e| e.into_inner());
        let file = f.as_mut()?;
        if let Some(gz) = &file.gz {
            return Some(gz.clone());
        }
        let plain = file.plain.take()?;
        use std::io::Write as _;
        let mut e = flate2::write::GzEncoder::new(
            Vec::with_capacity(plain.len() / 5),
            flate2::Compression::new(6),
        );
        e.write_all(plain.as_bytes()).ok()?;
        let gz = Arc::new(e.finish().ok()?);
        file.gz = Some(gz.clone());
        Some(gz)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bucket_gives_its_burst_then_its_rate() {
        let mut b = Bucket::new(3.0, 2.0);
        let t0 = b.last;
        assert!((0..3).all(|_| b.take(t0)));
        assert!(!b.take(t0), "the burst spent");
        assert!(!b.take(t0 + Duration::from_millis(400)));
        assert!(
            b.take(t0 + Duration::from_millis(600)),
            "one back in half a second"
        );
        assert!(b.full(t0 + Duration::from_secs(10)));
    }

    #[test]
    fn a_v6_address_is_its_slash_64() {
        let a: IpAddr = "2001:db8:1:2:aaaa::1".parse().unwrap();
        let b: IpAddr = "2001:db8:1:2:bbbb::9".parse().unwrap();
        let c: IpAddr = "2001:db8:1:3::1".parse().unwrap();
        assert_eq!(key_of(a), key_of(b));
        assert_ne!(key_of(a), key_of(c));
        let v4: IpAddr = "::ffff:192.0.2.7".parse().unwrap();
        assert_eq!(key_of(v4), "192.0.2.7");
    }

    #[test]
    fn who_a_connection_is_comes_from_the_stamp_else_cloudflare_s_address() {
        let head = |extra: &str| {
            super::super::settings::Head::parse(
                format!("GET /ws HTTP/1.1\r\nHost: x\r\n{extra}\r\n").as_bytes(),
            )
            .unwrap()
        };
        let h = head("CF-Connecting-IP: 192.0.2.7\r\n");
        assert_eq!(Client::of(Some(&h)), Client::Public("192.0.2.7".into()));
        let h = head("cf-connecting-ip: 2001:db8:1:2::9\r\n");
        assert_eq!(
            Client::of(Some(&h)),
            Client::Public("2001:db8:1:2::/64".into())
        );
        // (two, or not an address: nobody's)
        let h = head("CF-Connecting-IP: 192.0.2.7\r\nCF-Connecting-IP: 192.0.2.8\r\n");
        assert_eq!(Client::of(Some(&h)), Client::Local);
        let h = head("CF-Connecting-IP: someone\r\n");
        assert_eq!(Client::of(Some(&h)), Client::Local);
        // (the stamp first, as the court house has it)
        let h = head("CF-Connecting-IP: 192.0.2.7\r\nx-gorymatter-tailnet: 100.100.1.2\r\n");
        assert_eq!(Client::of(Some(&h)), Client::Tailnet("100.100.1.2".into()));
        assert_eq!(Client::of(Some(&head(""))), Client::Local);
    }

    #[test]
    fn the_game_full_too_many_from_one_place_and_joins_too_often_are_refused() {
        let admit = Admit::new(Most {
            conns: 4,
            players: 5,
            per_client: 3,
            joins_burst: 4.0,
            join_every: Duration::from_secs(60),
        });
        let now = Instant::now();
        let a = Client::Public("192.0.2.1".into());
        let b = Client::Public("192.0.2.2".into());
        let mut seats: Vec<Seat> = (0..3).map(|_| admit.seat(&a, now).unwrap()).collect();
        let e = admit.seat(&a, now).err().unwrap();
        assert_eq!(e.0, "full", "three from one place: {}", e.1);
        // (one leaves: a place, and its fourth join of the burst)
        seats.pop();
        seats.push(admit.seat(&a, now).unwrap());
        seats.pop();
        let e = admit.seat(&a, now).err().unwrap();
        assert_eq!(e.0, "too soon", "five joins in a minute: {}", e.1);
        seats.push(admit.seat(&b, now).unwrap());
        seats.push(admit.seat(&b, now).unwrap());
        seats.push(admit.seat(&b, now).unwrap());
        assert_eq!(admit.sessions(), 5);
        let e = admit.seat(&Client::Local, now).err().unwrap();
        assert_eq!(e.0, "full", "the game's five: {}", e.1);
        drop(seats);
        assert_eq!(admit.sessions(), 0);
        // this machine is held to the game's size only
        let local: Vec<Seat> = (0..5)
            .map(|_| admit.seat(&Client::Local, now).unwrap())
            .collect();
        assert_eq!(local.len(), 5);
        // and connections to theirs
        let c: Vec<Option<Conn>> = (0..6).map(|_| admit.conn()).collect();
        assert_eq!(c.iter().filter(|c| c.is_some()).count(), 4);
        drop(c);
        assert_eq!(admit.conns(), 0);
    }

    #[test]
    fn a_queue_drops_snapshots_past_its_soft_mark_and_ends_past_its_most() {
        let (tx, rx) = mpsc::channel();
        let out = Outbox::from(tx);
        // the welcome, however big, is not counted
        assert!(out.send(Out::Text("w".repeat(QUEUE_MOST + 1))).is_ok());
        assert_eq!(out.pipe.queued(), 0);
        let snap = vec![0u8; 100 << 10];
        let mut kept = 0;
        for _ in 0..40 {
            assert!(out.offer(Out::Bin(snap.clone())).is_ok());
            kept += 1;
        }
        assert!(out.pipe.queued() <= QUEUE_SOFT, "{}", out.pipe.queued());
        assert!(
            out.pipe.dropped.load(Ordering::Relaxed) >= 40 - 20,
            "dropped some"
        );
        // what must arrive still does, up to the most
        let text = "t".repeat(1 << 20);
        let mut sent = 0;
        while out.send(Out::Text(text.clone())).is_ok() {
            sent += 1;
            assert!(sent < 64);
        }
        assert!(out.pipe.closed());
        assert_eq!(out.pipe.why(), Some("too much waiting"));
        assert!(out.pipe.queued() <= QUEUE_MOST);
        drop(rx);
        let _ = kept;
    }
}
