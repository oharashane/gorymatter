//! The router in front of the game's releases (blue-green, D-33; the owner, 2026-11-01: "start
//! the new build along side the old one, new joiners join the new one, players on old server
//! are notified that a new build is up and can switch to it").
//!
//! It listens where the game did (`--bind`, any number) and hands each connection, whole, to
//! the release that is current when it arrives: the port in the first word of
//! `<state>/current` ("<port> <build>"). A connection stays with the release it was handed
//! to, so a game in progress carries on in the build it began in. If the current release does
//! not answer, the previous one (`<state>/previous`) takes the connection; if neither does,
//! the connection gets a 503.
//!
//! It reads one thing of HTTP, the first request's head, and copies bytes both ways after it
//! until either side closes. The game takes changes to its world's settings only from the
//! owner's tailnet devices (D-75), and only the router knows where a connection came in: on a
//! listener bound to a tailnet address, from a tailnet address, it stamps the head with the
//! peer's address (`STAMP`); on every connection it first takes out every line naming the
//! stamp, so no client can send one of its own. A tunnel that reaches the game from the
//! internet forwards to the public listener (below) or the loopback one, and neither ever
//! stamps. Addresses are never printed.
//!
//! The public listener (`--public`, D-114; the owner, 2026-11-05: "lets add an invite code and
//! push to gorymatter.com, family isn't on the tailscale to play") is gorymatter.com's way in,
//! through its tunnel. Every connection to it passes an invite gate (`Gate`) on its first head
//! before anything reaches a build, with gmgof's rules and cookie name, so a browser that has
//! the old game's cookie walks in: `?key=<word>` once (answered with the cookie and a 302 to the
//! same place without the word), then the cookie, or a machine's `Authorization: Bearer <key>`;
//! anything else gets a page asking for the word. The word is `GORYMATTER_INVITE`, the key
//! `GORYMATTER_ADMIN_KEY` (optional); without the word the listener does not start at all, and
//! neither is ever printed. One guess a request: two `key=`, two of the cookie or two
//! `Authorization` headers are asked again, never compared. It never stamps, and it takes out
//! every header in the game's own namespace (`x-gorymatter-*`), any `Authorization` and the
//! invite's cookie before the build sees the request, so to a build a request from it is one
//! from the internet: it can read, never change (D-75, D-76), and the word never reaches it.
//!
//! Only the first request on a public connection is ever served, which is why only the first
//! head is checked. A connection is not a person here: the tunnel's daemon keeps connections to
//! its origin open and sends whoever's request comes next down one of them, so a gate that let
//! a connection through would let a stranger's request ride on a family member's. So a request
//! that is not a WebSocket upgrade goes to the build asking it to close (`Connection: close`)
//! with exactly its own body, and nothing the client sends after that is passed on; the play
//! server answers one request a connection anyway (D-75). An upgrade carries the cookie like any
//! request and, once upgraded, the connection is one page's WebSocket, not requests.

use std::io::{Read, Write};
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// The tailnet peer a request came from (`crates/play/src/settings.rs` reads it by this name).
const STAMP: &str = "x-gorymatter-tailnet";
/// The longest first head read before giving up on a connection (bytes), and how long to wait.
const HEAD_MOST: usize = 16 * 1024;
const HEAD_WAIT: Duration = Duration::from_secs(10);
/// The invite's cookie: gmgof's name, so a browser that has it from the old game walks in.
const COOKIE: &str = "gmgof_key";
/// The longest request body the public listener passes on (bytes); the lab's largest is 8 kB.
const BODY_MOST: usize = 64 * 1024;
/// The page asking for the word (gmgof's, titled gorymatter): it sends the word as `?key=`.
const ASK: &str = r#"<!doctype html><meta charset="utf-8"><meta name=viewport content="width=device-width,initial-scale=1">
<title>gorymatter</title>
<body style="background:#111;color:#ddd;font-family:monospace;display:flex;align-items:center;justify-content:center;height:100vh;margin:0">
<form onsubmit="location.search='?key='+encodeURIComponent(this.k.value);return false">
  <div style="margin-bottom:8px">invite word?</div>
  <input name=k autofocus style="background:#222;color:#ddd;border:1px solid #555;padding:6px;font:inherit">
  <button style="background:#333;color:#ddd;border:1px solid #555;padding:6px;font:inherit">enter</button>
</form></body>"#;

/// Tailscale's addresses: 100.64.0.0/10 and fd7a:115c:a1e0::/48.
fn tailnet(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(a) => {
            let o = a.octets();
            o[0] == 100 && (o[1] & 0xc0) == 64
        }
        IpAddr::V6(a) => {
            let s = a.segments();
            s[0] == 0xfd7a && s[1] == 0x115c && s[2] == 0xa1e0
        }
    }
}

/// A request head (through its blank line) with every line naming the stamp taken out, a line
/// folded under another as well, and, for a tailnet peer, the stamp added as its last header.
fn rewrite(head: &[u8], peer: Option<IpAddr>) -> Vec<u8> {
    let body = head.strip_suffix(b"\r\n\r\n").unwrap_or(head);
    let mut out = Vec::with_capacity(head.len() + 64);
    for (i, line) in body.split(|&b| b == b'\n').enumerate() {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let start = line
            .iter()
            .position(|b| *b != b' ' && *b != b'\t')
            .unwrap_or(line.len());
        let named = line[start..]
            .get(..STAMP.len())
            .is_some_and(|n| n.eq_ignore_ascii_case(STAMP.as_bytes()));
        if i > 0 && named {
            continue;
        }
        out.extend_from_slice(line);
        out.extend_from_slice(b"\r\n");
    }
    if let Some(ip) = peer {
        out.extend_from_slice(format!("{STAMP}: {ip}\r\n").as_bytes());
    }
    out.extend_from_slice(b"\r\n");
    out
}

/// The first request's head from a client, and whatever came after it in the same reads; none
/// if it never ends, is too long or the client goes.
fn first_head(client: &mut TcpStream) -> Option<(Vec<u8>, Vec<u8>)> {
    let _ = client.set_read_timeout(Some(HEAD_WAIT));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        if buf.len() > HEAD_MOST {
            return None;
        }
        match client.read(&mut chunk) {
            Ok(0) | Err(_) => return None,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    };
    let _ = client.set_read_timeout(None);
    let rest = buf.split_off(end);
    Some((buf, rest))
}

/// The port a state file names (its first word), if any.
fn port_in(file: &Path) -> Option<u16> {
    std::fs::read_to_string(file)
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// A connection to the current release, or the previous one.
fn backend(state: &Path) -> Option<TcpStream> {
    for name in ["current", "previous"] {
        if let Some(port) = port_in(&state.join(name)) {
            let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
            if let Ok(s) = TcpStream::connect_timeout(&addr, Duration::from_secs(2)) {
                return Some(s);
            }
        }
    }
    None
}

/// Copies one way until the source closes, then closes the other side's writing half.
fn pipe(mut from: TcpStream, mut to: TcpStream) {
    let mut buf = [0u8; 16 * 1024];
    loop {
        match from.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if to.write_all(&buf[..n]).is_err() {
                    break;
                }
            }
        }
    }
    let _ = to.shutdown(Shutdown::Write);
    let _ = from.shutdown(Shutdown::Read);
}

/// A connection to a listener: stamped if the listener is the tailnet's and the peer on it.
fn handle(client: TcpStream, state: &Path, on_tailnet: bool) {
    let peer = client.peer_addr().ok().map(|a| a.ip().to_canonical());
    let stamp = peer.filter(|ip| on_tailnet && tailnet(*ip));
    forward(client, state, stamp);
}

/// The client's first head rewritten (`rewrite`), then everything copied both ways.
fn forward(mut client: TcpStream, state: &Path, stamp: Option<IpAddr>) {
    let _ = client.set_nodelay(true);
    let Some((head, rest)) = first_head(&mut client) else {
        return;
    };
    let Some(mut server) = backend(state) else {
        let mut c = client;
        let body = "the game is starting: try again in a moment";
        let _ = write!(
            c,
            "HTTP/1.1 503 Service Unavailable\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\nRetry-After: 5\r\n\r\n{body}",
            body.len()
        );
        return;
    };
    let _ = server.set_nodelay(true);
    let mut first = rewrite(&head, stamp);
    first.extend_from_slice(&rest);
    if server.write_all(&first).is_err() {
        return;
    }
    let (Ok(c2), Ok(s2)) = (client.try_clone(), server.try_clone()) else {
        return;
    };
    let up = std::thread::spawn(move || pipe(client, server));
    pipe(s2, c2);
    let _ = up.join();
}

// ---------------------------------------------------------------- the public listener (D-114)

/// The public listener's gate: the invite word, and a machine's bearer key if one is set.
/// Neither is ever printed or logged.
struct Gate {
    word: String,
    key: Option<String>,
}

/// What the gate makes of a request: through; the invite link (to this place without the word,
/// the cookie set); or asked for the word.
#[derive(Debug, PartialEq)]
enum Verdict {
    Pass,
    Enter(String),
    Ask,
}

/// Whether a byte may stand in a cookie's value as it is (RFC 6265's cookie-octet).
fn cookie_octet(b: u8) -> bool {
    matches!(b, 0x21 | 0x23..=0x2b | 0x2d..=0x3a | 0x3c..=0x5b | 0x5d..=0x7e)
}

/// Whether two secrets are the same, never stopping where they first differ: their lengths may
/// show in the time taken, their bytes do not.
fn same(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut d = 0u8;
    for (x, y) in a.iter().zip(b) {
        d |= x ^ y;
    }
    std::hint::black_box(d) == 0
}

/// A query value's bytes, `%XX` undone (what the page's form sends through
/// `encodeURIComponent`); a `%` that starts no escape is kept as it is.
fn unescape(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push(h << 4 | l);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

/// A request head as the public listener takes it: its target and its header lines (name,
/// value). None for anything else, which gets a 400: not text, a line ending that is not CRLF
/// or another control character, a line folded under another, a space before a colon, a target
/// that is not a path.
struct Asked<'a> {
    target: &'a str,
    headers: Vec<(&'a str, &'a str)>,
}

impl<'a> Asked<'a> {
    fn parse(head: &'a [u8]) -> Option<Asked<'a>> {
        let text = std::str::from_utf8(head.strip_suffix(b"\r\n\r\n")?).ok()?;
        let mut lines = text.split("\r\n");
        let first = lines.next()?;
        let mut words = first.split(' ');
        let (method, target, version) = (words.next()?, words.next()?, words.next()?);
        // (no tab in the request line either: a browser drops it from a Location, so "/\t/host"
        // would leave the site)
        if words.next().is_some()
            || method.is_empty()
            || !target.starts_with('/')
            || !version.starts_with("HTTP/1.")
            || first.contains('\t')
        {
            return None;
        }
        let mut headers = Vec::new();
        for line in std::iter::once(first).chain(lines.clone()) {
            if line.chars().any(|c| c.is_ascii_control() && c != '\t') {
                return None;
            }
        }
        for line in lines {
            let (name, value) = line.split_once(':')?;
            if name.is_empty() || name.contains([' ', '\t']) {
                return None;
            }
            headers.push((name, value.trim_matches([' ', '\t'])));
        }
        Some(Asked { target, headers })
    }

    /// Every value of a header, by name in any case.
    fn all(&self, name: &'a str) -> impl Iterator<Item = &'a str> + '_ {
        self.headers
            .iter()
            .filter(move |(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| *v)
    }
}

impl Gate {
    /// A gate for this word and key; none, and why, for a word that is unset or empty or that a
    /// cookie cannot carry, or a key that a header cannot.
    fn new(word: Option<String>, key: Option<String>) -> Result<Gate, &'static str> {
        let Some(word) = word.filter(|w| !w.is_empty()) else {
            return Err("GORYMATTER_INVITE is unset, empty or not text");
        };
        if !word.bytes().all(cookie_octet) {
            return Err(
                "GORYMATTER_INVITE has a character a cookie cannot carry (a space, a quote, a comma, a semicolon, a backslash or a control character)",
            );
        }
        let key = key.filter(|k| !k.is_empty());
        if key
            .as_ref()
            .is_some_and(|k| !k.bytes().all(|b| b.is_ascii_graphic()))
        {
            return Err("GORYMATTER_ADMIN_KEY has a character a header cannot carry");
        }
        Ok(Gate { word, key })
    }

    /// The gate from `GORYMATTER_INVITE` and `GORYMATTER_ADMIN_KEY`.
    fn from_env() -> Result<Gate, &'static str> {
        let var = |k: &str| std::env::var(k).ok();
        Gate::new(var("GORYMATTER_INVITE"), var("GORYMATTER_ADMIN_KEY"))
    }

    /// What a request's head is let do. The word in the query wins, so the address bar never
    /// keeps it longer than one hop; then the cookie; then the bearer. One guess a request: a
    /// query with two `key=`, two of the invite's cookie or two `Authorization` headers is
    /// asked again, never compared, or one request could try a thousand words and the cookie
    /// sent back would say which was right.
    fn judge(&self, req: &Asked) -> Verdict {
        let word = self.word.as_bytes();
        let (path, query) = req.target.split_once('?').unwrap_or((req.target, ""));
        let mut keys = Vec::new();
        let mut kept = Vec::new();
        for kv in query.split('&').filter(|kv| !kv.is_empty()) {
            match kv.strip_prefix("key=") {
                Some(v) => keys.push(v),
                None => kept.push(kv),
            }
        }
        if let [v] = keys[..]
            && same(&unescape(v), word)
        {
            // (to a path on this site only: "//host" or "/\host" would leave it)
            let path = if path.starts_with("//") || path.contains('\\') {
                "/"
            } else {
                path
            };
            return Verdict::Enter(if kept.is_empty() {
                path.to_string()
            } else {
                format!("{path}?{}", kept.join("&"))
            });
        }
        let cookies: Vec<&str> = req
            .all("cookie")
            .flat_map(|v| v.split(';'))
            .filter_map(|c| c.trim().split_once('='))
            .filter(|(n, _)| *n == COOKIE)
            .map(|(_, v)| v)
            .collect();
        if let [v] = cookies[..]
            && same(v.as_bytes(), word)
        {
            return Verdict::Pass;
        }
        let auths: Vec<&str> = req.all("authorization").collect();
        if let (Some(key), [v]) = (&self.key, &auths[..])
            && let Some((scheme, token)) = v.split_once(' ')
            && scheme.eq_ignore_ascii_case("bearer")
            && same(token.trim().as_bytes(), key.as_bytes())
        {
            return Verdict::Pass;
        }
        Verdict::Ask
    }
}

/// A short answer from the router itself, the connection closed after it.
fn say(mut c: TcpStream, status: &str, extra: &str, kind: &str, body: &str) {
    let _ = write!(
        c,
        "HTTP/1.1 {status}\r\n{extra}Content-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = c.flush();
    let _ = c.shutdown(Shutdown::Write);
    // (what the client sent and nobody read, drained a moment, a little of it, so that closing
    // is not a reset that loses the answer)
    let _ = c.set_read_timeout(Some(Duration::from_millis(200)));
    let until = std::time::Instant::now() + Duration::from_secs(1);
    let (mut sink, mut drained) = ([0u8; 4096], 0);
    while drained < 4 * BODY_MOST && std::time::Instant::now() < until {
        match c.read(&mut sink) {
            Ok(n) if n > 0 => drained += n,
            _ => break,
        }
    }
}

/// The head a build gets from the public listener: without the stamp, any other header in the
/// game's namespace, or `Authorization`; never stamped; and unless it is an upgrade, asking the
/// build to close after its answer.
fn public_head(head: &[u8], upgrade: bool) -> Vec<u8> {
    let body = head.strip_suffix(b"\r\n\r\n").unwrap_or(head);
    let mut out = Vec::with_capacity(head.len() + 32);
    for (i, line) in body.split(|&b| b == b'\n').enumerate() {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let name = line.split(|&b| b == b':').next().unwrap_or(line);
        let name = String::from_utf8_lossy(name).trim().to_ascii_lowercase();
        let hop = matches!(
            name.as_str(),
            "connection" | "keep-alive" | "proxy-connection"
        );
        if i > 0
            && (name.starts_with("x-gorymatter-")
                || name == STAMP
                || name == "authorization"
                || (hop && !upgrade))
        {
            continue;
        }
        // (the invite's cookie stops here too: the word never reaches a build)
        if i > 0 && name == "cookie" {
            let value = String::from_utf8_lossy(&line[line.len().min(7)..]);
            let others: Vec<&str> = value
                .split(';')
                .map(str::trim)
                .filter(|c| !c.is_empty() && c.split('=').next() != Some(COOKIE))
                .collect();
            if !others.is_empty() {
                out.extend_from_slice(format!("Cookie: {}\r\n", others.join("; ")).as_bytes());
            }
            continue;
        }
        out.extend_from_slice(line);
        out.extend_from_slice(b"\r\n");
    }
    if !upgrade {
        out.extend_from_slice(b"Connection: close\r\n");
    }
    out.extend_from_slice(b"\r\n");
    out
}

/// The rest of one request's body (`n` bytes) from the client to the build; then, if the client
/// sends anything more, it is using the connection again (a tunnel's daemon does, for whoever
/// comes next), and both connections end there, nothing of it passed on.
fn body_then_end(mut client: TcpStream, mut server: TcpStream, mut n: usize) {
    let mut buf = [0u8; 16 * 1024];
    while n > 0 {
        match client.read(&mut buf[..n.min(16 * 1024)]) {
            Ok(0) | Err(_) => return,
            Ok(k) => {
                if server.write_all(&buf[..k]).is_err() {
                    return;
                }
                n -= k;
            }
        }
    }
    if matches!(client.read(&mut buf[..1]), Ok(1)) {
        let _ = server.shutdown(Shutdown::Both);
        let _ = client.shutdown(Shutdown::Both);
    }
}

/// A connection to the public listener: its first head through the gate, then to a build as
/// one request (or one WebSocket), never stamped.
fn public(mut client: TcpStream, state: &Path, gate: &Gate) {
    let _ = client.set_nodelay(true);
    let Some((head, rest)) = first_head(&mut client) else {
        return;
    };
    let text = "text/plain; charset=utf-8";
    let Some(req) = Asked::parse(&head) else {
        return say(
            client,
            "400 Bad Request",
            "",
            text,
            "not a request this takes",
        );
    };
    match gate.judge(&req) {
        Verdict::Pass => {}
        Verdict::Ask => {
            return say(
                client,
                "401 Unauthorized",
                "",
                "text/html; charset=utf-8",
                ASK,
            );
        }
        Verdict::Enter(to) => {
            let cookie = format!(
                "Location: {to}\r\nSet-Cookie: {COOKIE}={}; Path=/; Max-Age=31536000; SameSite=Lax; HttpOnly; Secure\r\nReferrer-Policy: no-referrer\r\n",
                gate.word
            );
            return say(client, "302 Found", &cookie, text, "");
        }
    }
    let upgrade = req
        .all("upgrade")
        .any(|v| v.to_ascii_lowercase().contains("websocket"));
    if req.all("transfer-encoding").next().is_some() {
        return say(
            client,
            "411 Length Required",
            "",
            text,
            "a body needs its length",
        );
    }
    let lengths: Vec<&str> = req.all("content-length").collect();
    let len = match lengths.first() {
        None => 0,
        Some(l)
            if !l.is_empty()
                && lengths.iter().all(|x| x == l)
                && l.bytes().all(|b| b.is_ascii_digit()) =>
        {
            l.parse::<usize>().unwrap_or(usize::MAX)
        }
        Some(_) => return say(client, "400 Bad Request", "", text, "not a length"),
    };
    if len > BODY_MOST {
        return say(client, "413 Payload Too Large", "", text, "too long");
    }
    let Some(mut server) = backend(state) else {
        return say(
            client,
            "503 Service Unavailable",
            "Retry-After: 5\r\n",
            "text/plain",
            "the game is starting: try again in a moment",
        );
    };
    let _ = server.set_nodelay(true);
    let mut first = public_head(&head, upgrade);
    let (Ok(c2), Ok(s2)) = (client.try_clone(), server.try_clone()) else {
        return;
    };
    if upgrade {
        // (a WebSocket: one page's, both ways until either side closes)
        first.extend_from_slice(&rest);
        if server.write_all(&first).is_err() {
            return;
        }
        let up = std::thread::spawn(move || pipe(client, server));
        pipe(s2, c2);
        let _ = up.join();
        return;
    }
    // one request: its head and exactly its body (anything after it in the same reads is
    // dropped); then the answer, until the build closes
    let now = rest.len().min(len);
    first.extend_from_slice(&rest[..now]);
    if server.write_all(&first).is_err() {
        return;
    }
    let up = std::thread::spawn(move || body_then_end(c2, s2, len - now));
    let Ok(c3) = client.try_clone() else {
        return;
    };
    pipe(server, c3);
    let _ = client.shutdown(Shutdown::Both);
    let _ = up.join();
}

/// The public listener at `addr`, if its gate is there: without the word it is not started at
/// all (nothing is bound), and the log says why without saying the word.
fn open_public(addr: &str, gate: Result<Gate, &'static str>) -> Option<(TcpListener, Arc<Gate>)> {
    let gate = match gate {
        Ok(g) => g,
        Err(why) => {
            eprintln!("router: the public listener is not started: {why}");
            return None;
        }
    };
    match TcpListener::bind(addr) {
        Ok(l) => Some((l, Arc::new(gate))),
        Err(e) => {
            eprintln!("router: the public listener is not started: {e}");
            None
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut binds = Vec::new();
    let mut public_at: Option<String> = None;
    let mut state = std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".local/share/gorymatter"))
        .unwrap_or_else(|| PathBuf::from("."));
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--bind" if i + 1 < args.len() => {
                binds.push(args[i + 1].clone());
                i += 1;
            }
            "--public" if i + 1 < args.len() && public_at.is_none() => {
                public_at = Some(args[i + 1].clone());
                i += 1;
            }
            "--state" if i + 1 < args.len() => {
                state = PathBuf::from(&args[i + 1]);
                i += 1;
            }
            other => return Err(format!("router: unknown argument {other:?}").into()),
        }
        i += 1;
    }
    if binds.is_empty() && public_at.is_none() {
        return Err("router: where to listen? --bind <addr:port>, --public <addr:port>".into());
    }
    let mut threads = Vec::new();
    // the public listener, behind the invite (D-114): not started without its word
    if let Some(at) = &public_at
        && let Some((listener, gate)) = open_public(at, Gate::from_env())
    {
        println!(
            "router: public listener on port {}, behind the invite{}",
            at.rsplit(':').next().unwrap_or("?"),
            if gate.key.is_some() {
                " (a bearer key passes too)"
            } else {
                ""
            }
        );
        let state = state.clone();
        threads.push(std::thread::spawn(move || {
            for c in listener.incoming().flatten() {
                let (state, gate) = (state.clone(), gate.clone());
                std::thread::spawn(move || public(c, &state, &gate));
            }
        }));
    }
    if binds.is_empty() && threads.is_empty() {
        return Err("router: nothing to listen on".into());
    }
    for b in &binds {
        let listener = TcpListener::bind(b)?;
        // (a listener on a tailnet address is the tailnet's: its peers get the stamp)
        let on_tailnet = listener.local_addr().is_ok_and(|a| tailnet(a.ip()));
        let state = state.clone();
        threads.push(std::thread::spawn(move || {
            for c in listener.incoming().flatten() {
                let state = state.clone();
                std::thread::spawn(move || handle(c, &state, on_tailnet));
            }
        }));
    }
    if let Some(b) = binds.first() {
        println!(
            "router: listening on {} address(es), port {}, releases in {}",
            binds.len(),
            b.rsplit(':').next().unwrap_or("?"),
            state.display()
        );
    }
    for t in threads {
        let _ = t.join();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead;

    /// A stand-in release: answers the first request's head with its header lines (one a line,
    /// then a blank one), then each line after it with its name and the line.
    fn release(name: &'static str) -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                std::thread::spawn(move || {
                    let mut w = c.try_clone().unwrap();
                    let mut head = true;
                    for line in std::io::BufReader::new(c).lines().map_while(Result::ok) {
                        if head {
                            let _ = writeln!(w, "{line}");
                            head = !line.is_empty();
                        } else {
                            let _ = writeln!(w, "{name}: {line}");
                        }
                    }
                });
            }
        });
        port
    }

    fn front(state: PathBuf, stamp: Option<IpAddr>) -> std::net::SocketAddr {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                let state = state.clone();
                std::thread::spawn(move || match stamp {
                    // (a stamp given outright: the tailnet's peer this test cannot be)
                    Some(_) => forward(c, &state, stamp),
                    // (as a listener does: here loopback, so never stamped)
                    None => handle(c, &state, true),
                });
            }
        });
        at
    }

    /// Connects, sends a head with these extra lines, and reads back the head as the release
    /// got it.
    fn connect(
        at: std::net::SocketAddr,
        extra: &str,
    ) -> (std::io::BufReader<TcpStream>, Vec<String>) {
        let mut c = std::io::BufReader::new(TcpStream::connect(at).unwrap());
        write!(c.get_mut(), "GET / HTTP/1.1\r\nHost: game\r\n{extra}\r\n").unwrap();
        let mut got = Vec::new();
        loop {
            let mut line = String::new();
            c.read_line(&mut line).unwrap();
            let line = line.trim_end_matches(['\r', '\n']).to_string();
            if line.is_empty() {
                break;
            }
            got.push(line);
        }
        (c, got)
    }

    fn ask(c: &mut std::io::BufReader<TcpStream>, line: &str) -> String {
        writeln!(c.get_mut(), "{line}").unwrap();
        let mut back = String::new();
        c.read_line(&mut back).unwrap();
        back.trim().to_string()
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gm-router-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_game_in_progress_stays_on_its_build_and_new_joiners_go_to_the_new_one() {
        let dir = temp("blue-green");
        let (blue, green) = (release("blue"), release("green"));
        std::fs::write(dir.join("current"), format!("{blue} b1")).unwrap();
        let at = front(dir.clone(), None);
        let (mut first, _) = connect(at, "");
        assert_eq!(ask(&mut first, "hello"), "blue: hello");
        // a new build goes current: the game in progress stays; a new joiner goes to it
        std::fs::write(dir.join("previous"), format!("{blue} b1")).unwrap();
        std::fs::write(dir.join("current"), format!("{green} b2")).unwrap();
        let (mut second, _) = connect(at, "");
        assert_eq!(ask(&mut second, "hi"), "green: hi");
        assert_eq!(ask(&mut first, "still here"), "blue: still here");
        // the current one gone quiet: the previous takes new joiners
        std::fs::write(dir.join("current"), "1 b3").unwrap();
        let (mut third, _) = connect(at, "");
        assert_eq!(ask(&mut third, "anyone"), "blue: anyone");
        // neither answering: a 503
        std::fs::write(dir.join("previous"), "1 b0").unwrap();
        let mut fourth = std::io::BufReader::new(TcpStream::connect(at).unwrap());
        write!(fourth.get_mut(), "GET / HTTP/1.1\r\n\r\n").unwrap();
        let mut status = String::new();
        fourth.read_line(&mut status).unwrap();
        assert!(status.starts_with("HTTP/1.1 503"), "{status}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// No client can stamp its own request: every copy is taken out, whatever its case, a
    /// copy folded under another header too; only the router's own stamp goes on, once.
    #[test]
    fn the_stamp_is_the_router_s_alone() {
        let forged = "X-Gorymatter-Tailnet: 100.101.2.3\r\nx-gorymatter-TAILNET : 100.101.2.4\r\nX-Note: a\r\n x-gorymatter-tailnet: 100.101.2.5\r\nAccept: */*\r\n";
        let dir = temp("stamp");
        let blue = release("blue");
        std::fs::write(dir.join("current"), format!("{blue} b1")).unwrap();
        // the loopback listener (the tunnels' way in), even flagged as the tailnet's: no stamp
        let at = front(dir.clone(), None);
        let (mut c, got) = connect(at, forged);
        assert_eq!(
            got,
            ["GET / HTTP/1.1", "Host: game", "X-Note: a", "Accept: */*"]
        );
        assert_eq!(
            ask(&mut c, "then"),
            "blue: then",
            "the rest goes through untouched"
        );
        // a tailnet peer: its own address, once, last
        let peer: IpAddr = "100.64.7.8".parse().unwrap();
        let at = front(dir.clone(), Some(peer));
        let (_, got) = connect(at, forged);
        assert_eq!(
            got,
            [
                "GET / HTTP/1.1",
                "Host: game",
                "X-Note: a",
                "Accept: */*",
                "x-gorymatter-tailnet: 100.64.7.8"
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tailscale_s_addresses_and_no_others() {
        for ip in [
            "100.64.0.1",
            "100.127.255.254",
            "fd7a:115c:a1e0::1",
            "::ffff:100.100.1.1",
        ] {
            assert!(tailnet(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "100.63.255.255",
            "100.128.0.1",
            "127.0.0.1",
            "192.168.1.2",
            "8.8.8.8",
            "::1",
            "fd7a:115c:a1e1::1",
        ] {
            assert!(!tailnet(ip.parse().unwrap()), "{ip}");
        }
        assert_eq!(
            rewrite(b"GET / HTTP/1.1\r\n\r\n", None),
            b"GET / HTTP/1.1\r\n\r\n"
        );
    }

    // ------------------------------------------------------------ the public listener (D-114)

    /// A test word and key, nothing like the real ones.
    const WORD: &str = "test-word_7";
    const KEY: &str = "test-key-for-a-machine-0123456789";

    fn gate(key: bool) -> Gate {
        Gate::new(Some(WORD.into()), key.then(|| KEY.into())).unwrap()
    }

    /// A public listener in front of the releases in `state`.
    fn public_front(state: PathBuf, gate: Gate) -> std::net::SocketAddr {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let gate = Arc::new(gate);
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                let (state, gate) = (state.clone(), gate.clone());
                std::thread::spawn(move || public(c, &state, &gate));
            }
        });
        at
    }

    /// A stand-in build that, unlike the play server, keeps a connection open and answers every
    /// request on it: 200, its body the head and body it was sent. Each head it reads goes to
    /// the channel.
    fn build() -> (u16, std::sync::mpsc::Receiver<String>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                let tx = tx.clone();
                std::thread::spawn(move || {
                    let mut r = std::io::BufReader::new(c.try_clone().unwrap());
                    let mut w = c;
                    loop {
                        let mut head = String::new();
                        loop {
                            let mut line = String::new();
                            if r.read_line(&mut line).unwrap_or(0) == 0 {
                                return;
                            }
                            head.push_str(&line);
                            if line == "\r\n" {
                                break;
                            }
                        }
                        let len = head
                            .lines()
                            .find_map(|l| {
                                let l = l.to_ascii_lowercase();
                                l.strip_prefix("content-length:")?.trim().parse().ok()
                            })
                            .unwrap_or(0);
                        let mut body = vec![0; len];
                        if r.read_exact(&mut body).is_err() {
                            return;
                        }
                        let _ = tx.send(head.clone());
                        let out = format!("{head}{}", String::from_utf8_lossy(&body));
                        let _ = write!(
                            w,
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{out}",
                            out.len()
                        );
                    }
                });
            }
        });
        (port, rx)
    }

    /// One answer read off a connection: its status line, its header lines, its body.
    fn answer(r: &mut std::io::BufReader<TcpStream>) -> (String, Vec<String>, String) {
        let mut lines = Vec::new();
        loop {
            let mut line = String::new();
            r.read_line(&mut line).unwrap();
            let line = line.trim_end_matches(['\r', '\n']).to_string();
            if line.is_empty() {
                break;
            }
            lines.push(line);
        }
        let status = lines.remove(0);
        let len = lines
            .iter()
            .find_map(|l| {
                let (n, v) = l.split_once(':')?;
                n.eq_ignore_ascii_case("content-length")
                    .then(|| v.trim().parse::<usize>().ok())?
            })
            .unwrap_or(0);
        let mut body = vec![0; len];
        r.read_exact(&mut body).unwrap();
        (status, lines, String::from_utf8(body).unwrap())
    }

    /// Sends a request as it is written and reads one answer; the connection, for more.
    fn fetch(
        at: std::net::SocketAddr,
        req: &str,
    ) -> (String, Vec<String>, String, std::io::BufReader<TcpStream>) {
        let c = TcpStream::connect(at).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        (&c).write_all(req.as_bytes()).unwrap();
        let mut r = std::io::BufReader::new(c);
        let (status, head, body) = answer(&mut r);
        (status, head, body, r)
    }

    fn get(target: &str, extra: &str) -> String {
        format!("GET {target} HTTP/1.1\r\nHost: gorymatter.com\r\n{extra}\r\n")
    }

    /// A build behind a public listener: the listener, and the heads the build gets.
    fn behind(name: &str, key: bool) -> (std::net::SocketAddr, std::sync::mpsc::Receiver<String>) {
        let dir = temp(name);
        let (port, seen) = build();
        std::fs::write(dir.join("current"), format!("{port} b1")).unwrap();
        (public_front(dir, gate(key)), seen)
    }

    fn nothing_reached(seen: &std::sync::mpsc::Receiver<String>) -> bool {
        seen.recv_timeout(Duration::from_millis(300)).is_err()
    }

    #[test]
    fn without_the_word_the_public_listener_asks_for_it() {
        let (at, seen) = behind("ask", true);
        for target in ["/", "/lab/", "/lab/settings.json", "/ws", "/hub"] {
            let (status, head, body, _) = fetch(at, &get(target, ""));
            assert!(status.starts_with("HTTP/1.1 401"), "{target}: {status}");
            assert!(body.contains("<title>gorymatter</title>") && body.contains("invite word?"));
            assert!(head.contains(&"Cache-Control: no-store".to_string()));
            assert!(!head.iter().any(|h| h.starts_with("Set-Cookie")));
        }
        assert!(nothing_reached(&seen), "nothing went to the build");
    }

    #[test]
    fn a_wrong_word_or_key_is_asked_again() {
        let (at, seen) = behind("wrong", true);
        let short = &WORD[..WORD.len() - 1];
        let cases = [
            get("/?key=wrong", ""),
            get(&format!("/?key={WORD}x"), ""),
            get(&format!("/?key={short}"), ""),
            get(&format!("/?KEY={WORD}"), ""),
            get(&format!("/?xkey={WORD}"), ""),
            get("/", "Cookie: gmgof_key=wrong\r\n"),
            get("/", &format!("Cookie: gmgof_key={short}\r\n")),
            get("/", &format!("Cookie: GMGOF_KEY={WORD}\r\n")),
            get("/", &format!("Cookie: other_key={WORD}\r\n")),
            get("/", &format!("Cookie: x=gmgof_key={WORD}\r\n")),
            get("/", "Authorization: Bearer wrong\r\n"),
            get("/", &format!("Authorization: Basic {KEY}\r\n")),
            get("/", &format!("Authorization: Bearer {WORD}\r\n")),
            get("/", &format!("Authorization: Bearer {KEY}x\r\n")),
            // one guess a request: the right one among others is not looked at
            get(&format!("/?key=nope&key={WORD}"), ""),
            get(&format!("/?key={WORD}&key={WORD}"), ""),
            get(
                "/",
                &format!("Cookie: gmgof_key=nope; gmgof_key={WORD}\r\n"),
            ),
            get(
                "/",
                &format!("Cookie: gmgof_key=nope\r\nCookie: gmgof_key={WORD}\r\n"),
            ),
            get(
                "/",
                &format!("Authorization: Bearer nope\r\nAuthorization: Bearer {KEY}\r\n"),
            ),
        ];
        for req in &cases {
            let (status, head, ..) = fetch(at, req);
            assert!(status.starts_with("HTTP/1.1 401"), "{req:?}: {status}");
            assert!(!head.iter().any(|h| h.contains(WORD)), "{head:?}");
        }
        // no key set: no bearer passes at all
        let (at, seen2) = behind("no-key", false);
        let (status, ..) = fetch(at, &get("/", &format!("Authorization: Bearer {KEY}\r\n")));
        assert!(status.starts_with("HTTP/1.1 401"), "{status}");
        assert!(nothing_reached(&seen) && nothing_reached(&seen2));
    }

    #[test]
    fn the_invite_link_sets_the_cookie_and_leaves_the_word_out_of_the_address() {
        let (at, seen) = behind("enter", true);
        let cookie = format!(
            "Set-Cookie: gmgof_key={WORD}; Path=/; Max-Age=31536000; SameSite=Lax; HttpOnly; Secure"
        );
        let link = |target: &str| {
            let (status, head, _, _) = fetch(at, &get(target, ""));
            assert!(status.starts_with("HTTP/1.1 302"), "{target}: {status}");
            assert!(head.contains(&cookie), "{head:?}");
            let to = head
                .iter()
                .find_map(|h| h.strip_prefix("Location: "))
                .unwrap()
                .to_string();
            assert!(!to.contains(WORD) && !to.contains("key="), "{to}");
            to
        };
        assert_eq!(link(&format!("/lab/?a=1&key={WORD}&b=2")), "/lab/?a=1&b=2");
        assert_eq!(link(&format!("/?key={WORD}")), "/");
        // as the form sends it, every character escaped
        let escaped: String = WORD.bytes().map(|b| format!("%{b:02X}")).collect();
        assert_eq!(link(&format!("/hub?key={escaped}")), "/hub");
        // never off the site
        assert_eq!(link(&format!("//elsewhere.example/?key={WORD}")), "/");
        assert_eq!(link(&format!("/\\elsewhere.example/?key={WORD}")), "/");
        let (status, head, ..) = fetch(at, &get(&format!("/\t/elsewhere.example/?key={WORD}"), ""));
        assert!(status.starts_with("HTTP/1.1 400"), "a tab: {status}");
        assert!(!head.iter().any(|h| h.starts_with("Location")));
        assert!(nothing_reached(&seen), "the link itself goes nowhere");
        // and with the cookie it was given, in
        let (status, _, body, _) = fetch(
            at,
            &get("/lab/?a=1&b=2", &format!("Cookie: gmgof_key={WORD}\r\n")),
        );
        assert!(status.starts_with("HTTP/1.1 200"), "{status}");
        assert!(body.starts_with("GET /lab/?a=1&b=2 HTTP/1.1\r\n"), "{body}");
        // (the invite's cookie, its only one, taken out whole: the word stops at the router)
        assert!(!body.contains(WORD) && !body.contains("Cookie"), "{body}");
    }

    /// The cookie passes; the build gets the one request, asked to close after it, and nothing
    /// the client sends after it: not a second request a tunnel sent down the same connection
    /// (from someone else, without the cookie), not bytes beyond a body's length.
    #[test]
    fn the_cookie_passes_to_the_build_as_one_request() {
        let (at, seen) = behind("cookie", true);
        let first = get(
            "/lab/",
            &format!(
                "Cookie: theme=dark; gmgof_key={WORD}; x=1\r\nConnection: keep-alive\r\nKeep-Alive: timeout=5\r\n"
            ),
        );
        let second = get("/lab/reports.json", "");
        let (status, _, body, mut r) = fetch(at, &format!("{first}{second}"));
        assert!(status.starts_with("HTTP/1.1 200"), "{status}");
        let lines: Vec<&str> = body.lines().collect();
        assert_eq!(
            lines,
            [
                "GET /lab/ HTTP/1.1",
                "Host: gorymatter.com",
                "Cookie: theme=dark; x=1",
                "Connection: close",
                "",
            ]
        );
        // the second, sent in the same write, was dropped: the build saw one request
        assert!(seen.recv().unwrap().starts_with("GET /lab/ "));
        assert!(
            nothing_reached(&seen),
            "the second request never reached it"
        );
        // sent again down the same connection after the answer, as a tunnel's daemon does for
        // whoever comes next: the connection ends at once (no wait for a timeout), and nothing
        // of it reaches the build
        r.get_mut().write_all(second.as_bytes()).unwrap();
        let t0 = std::time::Instant::now();
        let mut more = String::new();
        let _ = r.read_line(&mut more);
        assert!(more.is_empty(), "{more}");
        assert!(t0.elapsed() < Duration::from_secs(2), "{:?}", t0.elapsed());
        assert!(nothing_reached(&seen));
        // a body: exactly its length goes on, and what follows it does not
        let post = format!(
            "POST /lab/feedback HTTP/1.1\r\nHost: gorymatter.com\r\nCookie: gmgof_key={WORD}\r\nContent-Length: 5\r\n\r\nhello{second}"
        );
        let (status, _, body, _) = fetch(at, &post);
        assert!(status.starts_with("HTTP/1.1 200"), "{status}");
        assert!(body.ends_with("\r\n\r\nhello"), "{body}");
        assert!(seen.recv().unwrap().starts_with("POST /lab/feedback "));
        assert!(nothing_reached(&seen));
        // a body sent after its head, in pieces, is waited for
        let c = TcpStream::connect(at).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let head = format!(
            "POST /lab/weird HTTP/1.1\r\nHost: gorymatter.com\r\nCookie: gmgof_key={WORD}\r\nContent-Length: 11\r\n\r\n"
        );
        (&c).write_all(head.as_bytes()).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        (&c).write_all(b"hello ").unwrap();
        std::thread::sleep(Duration::from_millis(50));
        (&c).write_all(b"world").unwrap();
        let (status, _, body) = answer(&mut std::io::BufReader::new(c));
        assert!(
            status.starts_with("HTTP/1.1 200") && body.ends_with("hello world"),
            "{body}"
        );
    }

    #[test]
    fn bodies_need_a_length_and_a_limit() {
        let (at, seen) = behind("bodies", true);
        let ok = format!("Cookie: gmgof_key={WORD}\r\n");
        let post =
            |extra: &str| format!("POST /lab/feedback HTTP/1.1\r\nHost: g\r\n{ok}{extra}\r\n");
        for (extra, want) in [
            ("Transfer-Encoding: chunked\r\n", "411"),
            ("Content-Length: 5\r\nContent-Length: 6\r\n", "400"),
            ("Content-Length: -1\r\n", "400"),
            ("Content-Length:\r\n", "400"),
            ("Content-Length: 99999999999999999999999\r\n", "413"),
            (&format!("Content-Length: {}\r\n", BODY_MOST + 1), "413"),
        ] {
            let (status, ..) = fetch(at, &post(extra));
            assert!(
                status.starts_with(&format!("HTTP/1.1 {want}")),
                "{extra:?}: {status}"
            );
        }
        assert!(nothing_reached(&seen));
    }

    #[test]
    fn a_bearer_passes_and_is_not_passed_on() {
        let (at, seen) = behind("bearer", true);
        for auth in [format!("Bearer {KEY}"), format!("bearer  {KEY} ")] {
            let (status, head, body, _) = fetch(
                at,
                &get("/lab/stats.json", &format!("Authorization: {auth}\r\n")),
            );
            assert!(status.starts_with("HTTP/1.1 200"), "{status}");
            assert!(
                !body.to_ascii_lowercase().contains("authorization"),
                "{body}"
            );
            assert!(!body.contains(KEY), "the key stops at the router");
            assert!(
                !head.iter().any(|h| h.starts_with("Set-Cookie")),
                "never cookied"
            );
            assert!(seen.recv().is_ok());
        }
    }

    /// The public listener never stamps, and takes out every copy a client sent, with anything
    /// else in the game's namespace; a copy it cannot read as a header line is refused whole.
    #[test]
    fn a_stamp_sent_to_the_public_listener_never_reaches_a_build() {
        let (at, seen) = behind("public-stamp", true);
        let forged = format!(
            "Cookie: gmgof_key={WORD}\r\nX-Gorymatter-Tailnet: 100.101.2.3\r\nx-gorymatter-TAILNET:100.64.0.9\r\nX-Gorymatter-Settings: 1\r\nAccept: */*\r\n"
        );
        let (status, _, body, _) = fetch(at, &get("/lab/settings", &forged));
        assert!(status.starts_with("HTTP/1.1 200"), "{status}");
        assert!(
            !body.to_ascii_lowercase().contains("x-gorymatter"),
            "{body}"
        );
        assert!(body.contains("Accept: */*"), "{body}");
        assert!(seen.recv().is_ok());
        // folded under another header, a space before its colon, a bare line feed: refused
        for odd in [
            format!(
                "Cookie: gmgof_key={WORD}\r\nX-Note: a\r\n x-gorymatter-tailnet: 100.101.2.5\r\n"
            ),
            format!("Cookie: gmgof_key={WORD}\r\nx-gorymatter-tailnet : 100.101.2.4\r\n"),
            format!("Cookie: gmgof_key={WORD}\nx-gorymatter-tailnet: 100.101.2.4\r\n"),
        ] {
            let (status, ..) = fetch(at, &get("/", &odd));
            assert!(status.starts_with("HTTP/1.1 400"), "{odd:?}: {status}");
        }
        assert!(nothing_reached(&seen));
    }

    /// A WebSocket's upgrade carries the cookie like any request; after it, both ways.
    #[test]
    fn a_websocket_with_the_cookie_goes_both_ways() {
        let dir = temp("public-ws");
        let blue = release("blue");
        std::fs::write(dir.join("current"), format!("{blue} b1")).unwrap();
        let at = public_front(dir.clone(), gate(false));
        let ws = "Upgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\n";
        let (mut c, got) = connect(at, &format!("{ws}Cookie: gmgof_key={WORD}\r\n"));
        assert!(got.contains(&"Connection: Upgrade".to_string()), "{got:?}");
        assert!(!got.contains(&"Connection: close".to_string()), "{got:?}");
        assert_eq!(ask(&mut c, "a frame"), "blue: a frame");
        assert_eq!(ask(&mut c, "another"), "blue: another");
        let (status, ..) = fetch(at, &get("/ws", ws));
        assert!(status.starts_with("HTTP/1.1 401"), "{status}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The --bind listeners (loopback and the tailnet's) know nothing of the invite.
    #[test]
    fn the_bind_listeners_are_as_they_were() {
        let dir = temp("bind-unchanged");
        let blue = release("blue");
        std::fs::write(dir.join("current"), format!("{blue} b1")).unwrap();
        let at = front(dir.clone(), None);
        let (mut c, got) = connect(at, "Connection: keep-alive\r\n");
        assert_eq!(
            got,
            ["GET / HTTP/1.1", "Host: game", "Connection: keep-alive"]
        );
        assert_eq!(ask(&mut c, "then"), "blue: then");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn without_the_word_the_public_listener_is_not_started() {
        for word in [
            None,
            Some(""),
            Some("two words"),
            Some("semi;colon"),
            Some("quo\"te"),
        ] {
            let e = Gate::new(word.map(String::from), None)
                .err()
                .expect("refused");
            assert!(word.is_none_or(|w| w.is_empty() || !e.contains(w)), "{e}");
        }
        assert!(Gate::new(Some(WORD.into()), Some("a key".into())).is_err());
        assert!(
            Gate::new(Some(WORD.into()), Some(String::new()))
                .unwrap()
                .key
                .is_none()
        );
        // nothing bound: the tunnel finds no listener rather than an open one
        let free = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        assert!(open_public(&free.to_string(), Gate::new(None, None)).is_none());
        assert!(TcpStream::connect(free).is_err(), "nothing listens");
        assert!(open_public(&free.to_string(), Ok(gate(false))).is_some());
    }

    #[test]
    fn secrets_compare_whole() {
        assert!(same(b"abc", b"abc"));
        assert!(!same(b"abc", b"abd") && !same(b"abc", b"ab") && !same(b"", b"a"));
        assert_eq!(unescape("a%41%7e%2"), b"aA~%2");
        assert_eq!(unescape("%zz%"), b"%zz%");
    }
}
