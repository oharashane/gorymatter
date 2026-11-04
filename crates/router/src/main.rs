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
//! stamp, so no client can send one of its own. The tunnels that reach the game from the
//! internet forward to the loopback listener, which never stamps. Addresses are never printed.

use std::io::{Read, Write};
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The tailnet peer a request came from (`crates/play/src/settings.rs` reads it by this name).
const STAMP: &str = "x-gorymatter-tailnet";
/// The longest first head read before giving up on a connection (bytes), and how long to wait.
const HEAD_MOST: usize = 16 * 1024;
const HEAD_WAIT: Duration = Duration::from_secs(10);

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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut binds = Vec::new();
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
            "--state" if i + 1 < args.len() => {
                state = PathBuf::from(&args[i + 1]);
                i += 1;
            }
            other => return Err(format!("router: unknown argument {other:?}").into()),
        }
        i += 1;
    }
    if binds.is_empty() {
        return Err("router: where to listen? --bind <addr:port>".into());
    }
    let mut threads = Vec::new();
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
    println!(
        "router: listening on {} address(es), port {}, releases in {}",
        binds.len(),
        binds[0].rsplit(':').next().unwrap_or("?"),
        state.display()
    );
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
}
