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
//! It knows nothing of HTTP or WebSockets: it copies bytes both ways until either side closes.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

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

fn handle(client: TcpStream, state: &Path) {
    let _ = client.set_nodelay(true);
    let Some(server) = backend(state) else {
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
        let state = state.clone();
        threads.push(std::thread::spawn(move || {
            for c in listener.incoming().flatten() {
                let state = state.clone();
                std::thread::spawn(move || handle(c, &state));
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

    /// A stand-in release on `port`: answers each line with its name and the line.
    fn release(name: &'static str) -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                std::thread::spawn(move || {
                    let mut w = c.try_clone().unwrap();
                    for line in std::io::BufReader::new(c).lines().map_while(Result::ok) {
                        let _ = writeln!(w, "{name}: {line}");
                    }
                });
            }
        });
        port
    }

    fn ask(c: &mut std::io::BufReader<TcpStream>, line: &str) -> String {
        writeln!(c.get_mut(), "{line}").unwrap();
        let mut back = String::new();
        c.read_line(&mut back).unwrap();
        back.trim().to_string()
    }

    #[test]
    fn a_game_in_progress_stays_on_its_build_and_new_joiners_go_to_the_new_one() {
        let dir = std::env::temp_dir().join(format!("gm-router-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (blue, green) = (release("blue"), release("green"));
        std::fs::write(dir.join("current"), format!("{blue} b1")).unwrap();
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let front = l.local_addr().unwrap();
        let state = dir.clone();
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                let state = state.clone();
                std::thread::spawn(move || handle(c, &state));
            }
        });
        let connect = || std::io::BufReader::new(TcpStream::connect(front).unwrap());
        let mut first = connect();
        assert_eq!(ask(&mut first, "hello"), "blue: hello");
        // a new build goes current: the game in progress stays; a new joiner goes to it
        std::fs::write(dir.join("previous"), format!("{blue} b1")).unwrap();
        std::fs::write(dir.join("current"), format!("{green} b2")).unwrap();
        let mut second = connect();
        assert_eq!(ask(&mut second, "hi"), "green: hi");
        assert_eq!(ask(&mut first, "still here"), "blue: still here");
        // the current one gone quiet: the previous takes new joiners
        std::fs::write(dir.join("current"), "1 b3").unwrap();
        let mut third = connect();
        assert_eq!(ask(&mut third, "anyone"), "blue: anyone");
        // neither answering: a 503
        std::fs::write(dir.join("previous"), "1 b0").unwrap();
        let mut fourth = connect();
        writeln!(fourth.get_mut(), "GET / HTTP/1.1").unwrap();
        let mut status = String::new();
        fourth.read_line(&mut status).unwrap();
        assert!(status.starts_with("HTTP/1.1 503"), "{status}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
