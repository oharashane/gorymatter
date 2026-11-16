//! Screen animations as text files (D-178; the owner, 2026-11-15: "let's utilize these awesome
//! screens in game for some ascii art, and ascii animations, and let's go all out with this").
//!
//! An animation is `screens/<name>.txt`: a header of `key = value` lines, then frames, each a block
//! of text as the screen shows it and, under it, an optional block of colours, one hex digit a cell
//! (`screens/README.md` has the whole format). The fonts the big words are drawn in are
//! `screens/font.txt`, pixels as `#` and `.`; the robots' broadcast's messages are
//! `screens/broadcast.txt`, a line each. Everything here is read and checked; the play server
//! sends the pages the library as JSON (`Library::json`) and, for each showing, only a name, the
//! tick it began and its values: the pages play the frames themselves.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use serde_json::{Value, json};

/// The colours: CGA's sixteen, by a hex digit.
pub const INKS: usize = 16;
/// The looks an eye may take, left to right (`look=-2` .. `look=2`).
pub const LOOKS: std::ops::RangeInclusive<i8> = -2..=2;
/// The directives a frame's line may hold, and the fonts; `@map ROWS` the town's map round the car
/// whose screen it is (D-178's addition: the page draws it from the server's road graph).
pub const DIRECTIVES: [&str; 9] = [
    "@text", "@big", "@mid", "@huge", "@wrap", "@type", "@marquee", "@bar", "@map",
];
/// The longest and shortest a frame may last (ms).
pub const MS_MOST: u32 = 60_000;
pub const MS_LEAST: u32 = 30;

/// One frame: how long it shows, its default colour and background, the way its eye looks (a
/// group of frames with looks fills one frame's time, the page showing the one whose look is
/// nearest the nearest player's), how much of it is noise each redraw (percent), its lines and
/// their colours.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub ms: u32,
    pub ink: u8,
    pub bg: u8,
    pub look: Option<i8>,
    pub noise: u8,
    pub lines: Vec<String>,
    pub inks: Vec<String>,
}

/// An animation file.
#[derive(Clone, Debug, PartialEq)]
pub struct Anim {
    pub name: String,
    pub about: String,
    pub cols: usize,
    pub lines: usize,
    pub looped: bool,
    /// The values it shows (`{name}` in its lines), as its header lists them.
    pub vars: Vec<String>,
    pub frames: Vec<Frame>,
}

impl Anim {
    /// The frames' times one after another: a group of looks counts once (its first's time). A
    /// group is the frames with looks one after another, until a frame with none or a look the
    /// group already has (which begins the next).
    pub fn slots(&self) -> Vec<(usize, u32)> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.frames.len() {
            out.push((i, self.frames[i].ms));
            if let Some(l) = self.frames[i].look {
                let mut seen = vec![l];
                while let Some(n) = self.frames.get(i + 1).and_then(|f| f.look) {
                    if seen.contains(&n) {
                        break;
                    }
                    seen.push(n);
                    i += 1;
                }
            }
            i += 1;
        }
        out
    }

    /// How long it lasts once through (ms).
    pub fn ms(&self) -> u32 {
        self.slots().iter().map(|s| s.1).sum()
    }

    /// How long it lasts once through, in the game's ticks (60 a second), rounded up.
    pub fn ticks(&self) -> u64 {
        (self.ms() as u64 * 60).div_ceil(1000)
    }

    /// As the page reads it.
    pub fn json(&self) -> Value {
        json!({
            "cols": self.cols,
            "lines": self.lines,
            "loop": self.looped,
            "frames": self.frames.iter().map(|f| {
                let mut o = json!({"ms": f.ms, "ink": f.ink, "bg": f.bg, "l": f.lines, "k": f.inks});
                if let Some(l) = f.look { o["look"] = json!(l); }
                if f.noise > 0 { o["noise"] = json!(f.noise); }
                o
            }).collect::<Vec<_>>(),
        })
    }
}

/// A hex digit's colour.
fn hex(c: char) -> Option<u8> {
    c.to_digit(16).map(|d| d as u8)
}

/// The placeholders `{name}` / `{name:fmt}` in `s`, by name.
pub fn placeholders(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(a) = rest.find('{') {
        let Some(b) = rest[a..].find('}') else {
            break;
        };
        let inner = &rest[a + 1..a + b];
        let name = inner.split(':').next().unwrap_or("");
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            out.push(name.to_string());
        }
        rest = &rest[a + b + 1..];
    }
    out
}

/// Reads an animation from its text: every problem, one line each.
pub fn parse(text: &str, name: &str) -> Result<Anim, Vec<String>> {
    let mut errors = Vec::new();
    let mut head: BTreeMap<String, String> = BTreeMap::new();
    let mut lines = text.lines().enumerate().peekable();
    // the header, until the first frame
    while let Some(&(n, l)) = lines.peek() {
        let t = l.trim();
        if t == "frame" || t.starts_with("frame ") {
            break;
        }
        lines.next();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        match t.split_once('=') {
            Some((k, v)) => {
                // (a comment after the value, `  # ...`)
                let v = match v.find(" #") {
                    Some(c) => &v[..c],
                    None => v,
                };
                head.insert(k.trim().to_string(), v.trim().to_string());
            }
            None => errors.push(format!("line {}: not `key = value`: {t:?}", n + 1)),
        }
    }
    let get = |k: &str| head.get(k).map(String::as_str);
    if get("anim") != Some(name) {
        errors.push(format!(
            "`anim = {name}` must name the file (it says {:?})",
            get("anim")
        ));
    }
    let about = get("about").unwrap_or("").to_string();
    if about.is_empty() {
        errors.push("no `about`: say what it is in a sentence".into());
    }
    let (cols, rows) = match get("size").map(|s| {
        s.split_whitespace()
            .map(|n| n.parse::<usize>())
            .collect::<Vec<_>>()
    }) {
        Some(v) if v.len() == 2 && v.iter().all(|n| n.is_ok()) => {
            let c = v[0].clone().unwrap_or(0);
            let r = v[1].clone().unwrap_or(0);
            if !(8..=80).contains(&c) || !(4..=40).contains(&r) {
                errors.push(format!("size {c} {r}: 8 to 80 columns, 4 to 40 lines"));
            }
            (c, r)
        }
        _ => {
            errors.push("`size = COLS LINES` missing or not two numbers".into());
            (40, 20)
        }
    };
    let ms0: u32 = match get("ms").map(str::parse::<u32>) {
        None => 1000,
        Some(Ok(m)) => m,
        Some(Err(_)) => {
            errors.push("`ms` is not a whole number".into());
            1000
        }
    };
    let ink0 = match get("ink") {
        None => 15,
        Some(s) => match s.parse::<u8>() {
            Ok(v) if (v as usize) < INKS => v,
            _ => {
                errors.push(format!("`ink = {s}`: a colour 0 to 15"));
                15
            }
        },
    };
    let bg0 = match get("bg") {
        None => 0,
        Some(s) => match s.parse::<u8>() {
            Ok(v) if (v as usize) < INKS => v,
            _ => {
                errors.push(format!("`bg = {s}`: a colour 0 to 15"));
                0
            }
        },
    };
    let looped = match get("loop") {
        None | Some("no") | Some("false") => false,
        Some("yes") | Some("true") => true,
        Some(s) => {
            errors.push(format!("`loop = {s}`: yes or no"));
            false
        }
    };
    let vars: Vec<String> = get("vars")
        .map(|s| {
            s.split(|c: char| c == ',' || c.is_whitespace())
                .filter(|v| !v.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    for k in head.keys() {
        if !["anim", "about", "size", "ms", "ink", "bg", "loop", "vars"].contains(&k.as_str()) {
            errors.push(format!("unknown key `{k}`"));
        }
    }
    // the frames
    let mut frames: Vec<Frame> = Vec::new();
    // (which block a line goes to: the frame's text or its colours; `ink same` takes none)
    let mut in_ink = false;
    let mut ink_same = false;
    let mut at_line = 0;
    for (n, l) in lines {
        let t = l.trim_end();
        let word = t.trim();
        if word == "frame" || word.starts_with("frame ") {
            let mut f = Frame {
                ms: ms0,
                ink: ink0,
                bg: bg0,
                look: None,
                noise: 0,
                lines: Vec::new(),
                inks: Vec::new(),
            };
            for opt in word.split_whitespace().skip(1) {
                let (k, v) = opt.split_once('=').unwrap_or((opt, ""));
                let bad = |e: &mut Vec<String>| {
                    e.push(format!("line {}: frame option {opt:?}", n + 1));
                };
                match k {
                    "ms" => match v.parse() {
                        Ok(m) => f.ms = m,
                        Err(_) => bad(&mut errors),
                    },
                    "ink" => match v.parse::<u8>() {
                        Ok(c) if (c as usize) < INKS => f.ink = c,
                        _ => bad(&mut errors),
                    },
                    "bg" => match v.parse::<u8>() {
                        Ok(c) if (c as usize) < INKS => f.bg = c,
                        _ => bad(&mut errors),
                    },
                    "look" => match v.parse::<i8>() {
                        Ok(c) if LOOKS.contains(&c) => f.look = Some(c),
                        _ => bad(&mut errors),
                    },
                    "noise" => match v.parse::<u8>() {
                        Ok(c) if c <= 100 => f.noise = c,
                        _ => bad(&mut errors),
                    },
                    _ => bad(&mut errors),
                }
            }
            if !(MS_LEAST..=MS_MOST).contains(&f.ms) {
                errors.push(format!(
                    "line {}: a frame of {} ms ({MS_LEAST} to {MS_MOST})",
                    n + 1,
                    f.ms
                ));
            }
            frames.push(f);
            in_ink = false;
            ink_same = false;
            at_line = n + 1;
            continue;
        }
        let Some(f) = frames.last_mut() else {
            continue;
        };
        if word == "ink" || word == "ink same" {
            if in_ink {
                errors.push(format!("line {}: a second `ink` in one frame", n + 1));
            }
            in_ink = true;
            if word == "ink same" {
                ink_same = true;
                // (the frame before's colours again)
                let k = frames.len();
                if k < 2 {
                    errors.push(format!("line {}: `ink same` on the first frame", n + 1));
                } else {
                    let prev = frames[k - 2].inks.clone();
                    if let Some(f) = frames.last_mut() {
                        f.inks = prev;
                    }
                }
            }
            continue;
        }
        if ink_same {
            if !word.is_empty() {
                errors.push(format!("line {}: colours after `ink same`", n + 1));
            }
            continue;
        }
        if in_ink {
            if t.chars()
                .any(|c| !(c == ' ' || c == '.' || hex(c).is_some()))
            {
                errors.push(format!(
                    "line {}: a colour line holds only hex digits, spaces and dots",
                    n + 1
                ));
            }
            f.inks.push(t.to_string());
        } else {
            f.lines.push(t.to_string());
        }
    }
    let _ = at_line;
    // (the blank lines between frames are nobody's)
    for f in frames.iter_mut() {
        while f.lines.last().is_some_and(|l| l.trim().is_empty()) {
            f.lines.pop();
        }
        while f.inks.last().is_some_and(|l| l.trim().is_empty()) {
            f.inks.pop();
        }
    }
    if frames.is_empty() {
        errors.push("no frames".into());
    }
    for (k, f) in frames.iter().enumerate() {
        // every frame fits the screen, its directives known and their lines fit
        let mut taken = 0usize;
        for (r, l) in f.lines.iter().enumerate() {
            if let Some(d) = l.strip_prefix('@') {
                let word = format!("@{}", d.split_whitespace().next().unwrap_or(""));
                if !DIRECTIVES.contains(&word.as_str()) {
                    errors.push(format!("frame {}: line {}: unknown {word}", k + 1, r + 1));
                    continue;
                }
                let parts: Vec<&str> = d.split_whitespace().collect();
                // (the map: its lines down, nothing else)
                if word == "@map" {
                    match parts.get(1).and_then(|n| n.parse::<usize>().ok()) {
                        Some(n) if n >= 2 && r + n <= rows => taken = taken.max(r + n),
                        _ => errors.push(format!(
                            "frame {}: line {}: @map ROWS, 2 or more lines that fit the screen",
                            k + 1,
                            r + 1
                        )),
                    }
                    continue;
                }
                let need = match word.as_str() {
                    "@marquee" => 3,
                    "@wrap" | "@type" | "@bar" => 4,
                    _ => 3,
                };
                if parts.len() < need {
                    errors.push(format!(
                        "frame {}: line {}: {word} needs {} words after it",
                        k + 1,
                        r + 1,
                        need - 1
                    ));
                    continue;
                }
                if word != "@marquee" {
                    let a = parts[1];
                    if !matches!(a, "left" | "center" | "right") && a.parse::<usize>().is_err() {
                        errors.push(format!(
                            "frame {}: line {}: {word}'s place {a:?}: left, center, right or a column",
                            k + 1,
                            r + 1
                        ));
                    }
                }
                let ink = if word == "@marquee" {
                    parts[1]
                } else {
                    parts[2]
                };
                if ink != "-" && !(ink.len() == 1 && ink.chars().all(|c| hex(c).is_some())) {
                    errors.push(format!(
                        "frame {}: line {}: {word}'s colour {ink:?}: a hex digit or -",
                        k + 1,
                        r + 1
                    ));
                }
                if matches!(word.as_str(), "@wrap" | "@type" | "@bar" | "@marquee") {
                    let i = if word == "@marquee" { 2 } else { 3 };
                    if parts[i].parse::<f32>().map_or(true, |v| v <= 0.0) {
                        errors.push(format!(
                            "frame {}: line {}: {word}'s number {:?}",
                            k + 1,
                            r + 1,
                            parts[i]
                        ));
                    }
                }
                taken = taken.max(r + 1);
            } else {
                // (a placeholder is as wide as what it is given, so only plain text is measured)
                if placeholders(l).is_empty() && l.chars().count() > cols {
                    errors.push(format!(
                        "frame {}: line {} is {} wide, the screen {cols}",
                        k + 1,
                        r + 1,
                        l.chars().count()
                    ));
                }
                taken = taken.max(r + 1);
            }
        }
        if taken > rows {
            errors.push(format!(
                "frame {}: {} lines, the screen {rows}",
                k + 1,
                f.lines.len()
            ));
        }
        if f.inks.len() > rows {
            errors.push(format!("frame {}: {} colour lines", k + 1, f.inks.len()));
        }
        for v in f.lines.iter().flat_map(|l| placeholders(l)) {
            if !vars.contains(&v) {
                errors.push(format!(
                    "frame {}: {{{v}}} is not in its `vars` ({})",
                    k + 1,
                    vars.join(" ")
                ));
            }
        }
    }
    if errors.is_empty() {
        Ok(Anim {
            name: name.to_string(),
            about,
            cols,
            lines: rows,
            looped,
            vars,
            frames,
        })
    } else {
        Err(errors)
    }
}

/// Reads `screens/<name>.txt` at `path`.
pub fn load(path: &Path) -> Result<Anim, Vec<String>> {
    let text =
        std::fs::read_to_string(path).map_err(|e| vec![format!("{}: {e}", path.display())])?;
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    parse(&text, &name)
}

/// A font: its height in pixels and each glyph's rows of `#` and `.`.
#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    pub height: usize,
    pub glyphs: BTreeMap<char, Vec<String>>,
}

/// Reads `screens/font.txt`: `font NAME HEIGHT` begins a font; then a line with one character (or
/// `space`) begins its glyph, and HEIGHT rows of `#` and `.` follow, all one width.
pub fn parse_fonts(text: &str) -> Result<BTreeMap<String, Font>, Vec<String>> {
    let mut errors = Vec::new();
    let mut fonts: BTreeMap<String, Font> = BTreeMap::new();
    let mut font: Option<String> = None;
    let mut glyph: Option<char> = None;
    for (n, l) in text.lines().enumerate() {
        let t = l.trim();
        if t.is_empty() || (t.starts_with('#') && t.len() > 1 && t.contains(' ')) {
            continue;
        }
        if let Some(rest) = t.strip_prefix("font ") {
            let p: Vec<&str> = rest.split_whitespace().collect();
            match (p.first(), p.get(1).and_then(|h| h.parse::<usize>().ok())) {
                (Some(name), Some(h)) if (3..=12).contains(&h) => {
                    fonts.insert(
                        name.to_string(),
                        Font {
                            height: h,
                            glyphs: BTreeMap::new(),
                        },
                    );
                    font = Some(name.to_string());
                    glyph = None;
                }
                _ => errors.push(format!("line {}: `font NAME HEIGHT` (3 to 12)", n + 1)),
            }
            continue;
        }
        let Some(f) = font.as_ref().and_then(|f| fonts.get_mut(f)) else {
            errors.push(format!("line {}: before any `font`", n + 1));
            continue;
        };
        let is_row = !t.is_empty() && t.chars().all(|c| c == '#' || c == '.');
        let open = glyph.is_some_and(|g| f.glyphs.get(&g).is_some_and(|r| r.len() < f.height));
        if open && is_row {
            if let Some(rows) = glyph.and_then(|g| f.glyphs.get_mut(&g)) {
                if rows.first().is_some_and(|r| r.len() != t.len()) {
                    errors.push(format!("line {}: a row of another width", n + 1));
                }
                rows.push(t.to_string());
            }
            continue;
        }
        let c = if t == "space" {
            ' '
        } else if t.chars().count() == 1 {
            t.chars().next().unwrap_or(' ')
        } else {
            errors.push(format!(
                "line {}: a glyph's name is one character or `space`",
                n + 1
            ));
            continue;
        };
        if open {
            errors.push(format!("line {}: the glyph before is short of rows", n + 1));
        }
        f.glyphs.insert(c, Vec::new());
        glyph = Some(c);
    }
    for (name, f) in &fonts {
        for (c, rows) in &f.glyphs {
            if rows.len() != f.height {
                errors.push(format!(
                    "font {name}: {c:?} has {} rows of {}",
                    rows.len(),
                    f.height
                ));
            }
        }
    }
    if errors.is_empty() {
        Ok(fonts)
    } else {
        Err(errors)
    }
}

/// A message of the robots' broadcast: its kind (the animation that shows it is `msg-<kind>`), its
/// headline (big; may be empty) and its words.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub kind: String,
    pub head: String,
    pub text: String,
}

impl Message {
    /// The values it needs (`{player}`, `{killed}`, ...).
    pub fn needs(&self) -> Vec<String> {
        let mut v = placeholders(&self.head);
        v.extend(placeholders(&self.text));
        v.sort();
        v.dedup();
        v
    }
}

/// Reads `screens/broadcast.txt`: `KIND: HEAD | TEXT` or `KIND: TEXT` a line; `#` comments.
pub fn parse_messages(text: &str) -> Result<Vec<Message>, Vec<String>> {
    let mut errors = Vec::new();
    let mut out = Vec::new();
    for (n, l) in text.lines().enumerate() {
        let t = l.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let Some((kind, rest)) = t.split_once(':') else {
            errors.push(format!("line {}: `KIND: TEXT`", n + 1));
            continue;
        };
        let kind = kind.trim();
        if kind.is_empty() || !kind.chars().all(|c| c.is_ascii_lowercase()) {
            errors.push(format!(
                "line {}: the kind {kind:?} (lower case letters)",
                n + 1
            ));
            continue;
        }
        let (head, text) = match rest.split_once(" | ") {
            Some((h, x)) => (h.trim().to_string(), x.trim().to_string()),
            None => (String::new(), rest.trim().to_string()),
        };
        if text.is_empty() {
            errors.push(format!("line {}: no words", n + 1));
            continue;
        }
        out.push(Message {
            kind: kind.to_string(),
            head,
            text,
        });
    }
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}

/// Every animation, the fonts and the messages, read from `screens/` under the root, and the JSON
/// the pages are given (its key changes when any file does).
pub struct Library {
    pub anims: BTreeMap<String, Anim>,
    pub fonts: BTreeMap<String, Font>,
    pub messages: Vec<Message>,
    pub json: Arc<String>,
    pub key: String,
    /// Each file's modification time when read.
    stamps: Vec<(PathBuf, Option<SystemTime>)>,
}

/// The folder's files, sorted, with their modification times.
fn stamps(dir: &Path) -> Vec<(PathBuf, Option<SystemTime>)> {
    let mut v: Vec<(PathBuf, Option<SystemTime>)> = std::fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "txt"))
                .map(|p| {
                    let t = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
                    (p, t)
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// FNV-1a over the bytes, 16 hex digits.
fn fnv(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

impl Library {
    /// Reads `screens/` under `root`: every problem in every file, each line saying its file.
    pub fn read(root: &Path) -> Result<Library, Vec<String>> {
        let dir = root.join("screens");
        let files = stamps(&dir);
        let mut errors = Vec::new();
        let mut anims = BTreeMap::new();
        let mut fonts = BTreeMap::new();
        let mut messages = Vec::new();
        for (p, _) in &files {
            let name = p
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let text = match std::fs::read_to_string(p) {
                Ok(t) => t,
                Err(e) => {
                    errors.push(format!("screens/{name}.txt: {e}"));
                    continue;
                }
            };
            let said = |e: Vec<String>| {
                e.into_iter()
                    .map(|l| format!("screens/{name}.txt: {l}"))
                    .collect::<Vec<_>>()
            };
            match name.as_str() {
                "font" => match parse_fonts(&text) {
                    Ok(f) => fonts = f,
                    Err(e) => errors.extend(said(e)),
                },
                "broadcast" => match parse_messages(&text) {
                    Ok(m) => messages = m,
                    Err(e) => errors.extend(said(e)),
                },
                _ => match parse(&text, &name) {
                    Ok(a) => {
                        anims.insert(name, a);
                    }
                    Err(e) => errors.extend(said(e)),
                },
            }
        }
        for m in &messages {
            if !anims.contains_key(&format!("msg-{}", m.kind)) {
                errors.push(format!(
                    "screens/broadcast.txt: a message of kind {:?} and no screens/msg-{}.txt",
                    m.kind, m.kind
                ));
            }
        }
        for f in ["big", "small"] {
            if !fonts.contains_key(f) {
                errors.push(format!("screens/font.txt: no font {f:?}"));
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let json = json!({
            "anims": anims.iter().map(|(k, a)| (k.clone(), a.json())).collect::<serde_json::Map<_, _>>(),
            "fonts": fonts.iter().map(|(k, f)| (k.clone(), json!({"h": f.height, "g": f.glyphs.iter().map(|(c, r)| (c.to_string(), json!(r))).collect::<serde_json::Map<_, _>>()}))).collect::<serde_json::Map<_, _>>(),
        })
        .to_string();
        let key = fnv(json.as_bytes());
        Ok(Library {
            anims,
            fonts,
            messages,
            json: Arc::new(json),
            key,
            stamps: files,
        })
    }

    /// Whether a file in `screens/` changed, came or went since this was read.
    pub fn stale(&self, root: &Path) -> bool {
        stamps(&root.join("screens")) != self.stamps
    }

    /// Animation `name`'s length in ticks (`u64::MAX` for one that loops); none if no such file.
    pub fn ticks(&self, name: &str) -> Option<u64> {
        self.anims
            .get(name)
            .map(|a| if a.looped { u64::MAX } else { a.ticks() })
    }
}

/// The library at the repo's root, one a process, read again when a file changes
/// (`refresh`); an empty one if the folder has a problem (said on stderr).
pub fn library() -> Arc<Library> {
    lib().lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn lib() -> &'static Mutex<Arc<Library>> {
    static LIB: std::sync::OnceLock<Mutex<Arc<Library>>> = std::sync::OnceLock::new();
    LIB.get_or_init(|| {
        let root = lab::motion::repo_root();
        Mutex::new(Arc::new(Library::read(&root).unwrap_or_else(|e| {
            for l in &e {
                eprintln!("screens: {l}");
            }
            Library::empty()
        })))
    })
}

/// Reads `screens/` again if a file changed: the new library if it did and reads cleanly (a
/// folder with a problem keeps the old one, the problems on stderr).
pub fn refresh() -> Option<Arc<Library>> {
    let root = lab::motion::repo_root();
    let cur = library();
    if !cur.stale(&root) {
        return None;
    }
    match Library::read(&root) {
        Ok(l) => {
            let l = Arc::new(l);
            *lib().lock().unwrap_or_else(|e| e.into_inner()) = l.clone();
            Some(l)
        }
        Err(e) => {
            for l in &e {
                eprintln!("screens: {l}");
            }
            // (not read again until a file changes once more)
            let mut keep = Library::clone_of(&cur);
            keep.stamps = stamps(&root.join("screens"));
            *lib().lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(keep);
            None
        }
    }
}

impl Library {
    fn empty() -> Library {
        let json = r#"{"anims":{},"fonts":{}}"#.to_string();
        Library {
            anims: BTreeMap::new(),
            fonts: BTreeMap::new(),
            messages: Vec::new(),
            key: fnv(json.as_bytes()),
            json: Arc::new(json),
            stamps: Vec::new(),
        }
    }

    fn clone_of(l: &Library) -> Library {
        Library {
            anims: l.anims.clone(),
            fonts: l.fonts.clone(),
            messages: l.messages.clone(),
            json: l.json.clone(),
            key: l.key.clone(),
            stamps: l.stamps.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "# a test\nanim = t\nabout = A test.\nsize = 10 4\nms = 500\nvars = name\nframe\nHI {name}\nink\nee\nframe ms=100 look=-1\n(o )\nframe look=1\n( o)\nframe\n@big center e GO\n";

    #[test]
    fn an_animation_reads() {
        let a = parse(ONE, "t").expect("it reads");
        assert_eq!((a.cols, a.lines, a.frames.len()), (10, 4, 4));
        assert_eq!(a.frames[0].ms, 500);
        assert_eq!(a.frames[0].inks, vec!["ee".to_string()]);
        assert_eq!(a.frames[1].look, Some(-1));
        // (the look group counts once, by its first's time)
        assert_eq!(a.slots(), vec![(0, 500), (1, 100), (3, 500)]);
        assert_eq!(a.ms(), 1100);
        assert_eq!(a.ticks(), 66);
    }

    #[test]
    fn its_problems_are_said() {
        let bad = ONE
            .replace("anim = t", "anim = u")
            .replace("vars = name", "vars = other")
            .replace("@big center", "@bigger center");
        let e = parse(&bad, "t").expect_err("problems");
        assert!(e.iter().any(|l| l.contains("must name the file")), "{e:?}");
        assert!(
            e.iter().any(|l| l.contains("{name} is not in its `vars`")),
            "{e:?}"
        );
        assert!(e.iter().any(|l| l.contains("unknown @bigger")), "{e:?}");
        let wide = ONE.replace("(o )", "(o )..........");
        assert!(
            parse(&wide, "t")
                .expect_err("too wide")
                .iter()
                .any(|l| l.contains("wide"))
        );
    }

    #[test]
    fn fonts_and_messages_read() {
        let f = parse_fonts("font tiny 3\nA\n.#.\n###\n#.#\nspace\n..\n..\n..\n").expect("fonts");
        assert_eq!(f["tiny"].glyphs[&'A'], vec![".#.", "###", "#.#"]);
        assert_eq!(f["tiny"].glyphs[&' '].len(), 3);
        let m = parse_messages("# x\nslogan: CALM IS GOOD.\nnotice: {player} | WE SEE YOU.\n")
            .expect("messages");
        assert_eq!(m[1].head, "{player}");
        assert_eq!(m[1].needs(), vec!["player".to_string()]);
    }

    /// Every file in `screens/` reads cleanly.
    #[test]
    fn the_screens_folder_reads() {
        let lib =
            Library::read(&lab::motion::repo_root()).unwrap_or_else(|e| panic!("{}", e.join("\n")));
        assert!(!lib.anims.is_empty());
        println!(
            "screens: {} animations, {} fonts, {} messages, the library {} bytes",
            lib.anims.len(),
            lib.fonts.len(),
            lib.messages.len(),
            lib.json.len()
        );
    }
}
