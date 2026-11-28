//! The tour (D-210): a page for each car, creature and ability, behind the scenes. Its head and its
//! opening words are written by hand in `demo/wiki/tour/<id>.tour` (a topic page's rules: every
//! quote checked against its source, every number inside a quote); everything after them is made
//! here from the repo: the record in order (each decision named in the head and every addition to
//! it, with the owner's own words), what was tried and dropped, what was measured, what is still
//! open, and the ballpark numbers (revisions, commits, training, tests, films). The model the page
//! shows turning is `tour-<id>.json`, which `play --tour` writes; the films are small copies
//! `scripts/wiki-films.sh` makes, listed in `films.json`.
//!
//! A tour file's head, `key: value` up to a blank line:
//! - `title`, `kind` (vehicle, creature or feature), `summary`, `order` (its place in the tour)
//! - `model: KIND NAME` what `play --tour` makes for it (none: the page shows no model)
//! - `decisions:` the D-numbers whose story it is; `words:` what the record calls it (counted)
//! - `files:` the repo paths that are it (git log counts their commits); `covers:` the vehicle files
//!   it stands for; `bodies:` the bodies and brains it stands for
//! - `runs:` training logs by name under `train/runs` (`*` any run of letters); `policies:` the
//!   folders under `policies/` its kept brains are in
//! - `tests:` the test files that measure it; `films:` where its films are, under any worktree
//!   (`train/runs/firedog/*.mp4`)

use super::*;

/// The tour's pages.
pub(super) const TOUR_DIR: &str = "demo/wiki/tour";
/// What `scripts/wiki-films.sh` writes: each page's small films.
const FILMS: &str = "demo/wiki/films.json";
/// The creatures' own code: each must be a creature page's file.
const CREATURE_FILES: [&str; 5] = [
    "crates/play/src/spider.rs",
    "crates/play/src/bats.rs",
    "crates/play/src/dog.rs",
    "crates/play/src/trooper.rs",
    "crates/play/src/police.rs",
];
/// Words that mark a sentence as something tried and not kept.
const DROPPED: [&str; 23] = [
    "was dropped",
    "were dropped",
    "is dropped",
    "are dropped",
    "and dropped",
    "dropped it",
    "was tried",
    "were tried",
    "tried first",
    "not shipped",
    "unshipped",
    "held back",
    "reverted",
    "did not work",
    "abandoned",
    "gave up",
    "dead end",
    "taken out again",
    "off again",
    "no clear gain",
    "ruled out",
    "training paused",
    "stays off",
];
/// A bullet's bold opening that marks what is still open.
const OPEN: [&str; 8] = [
    "For the owner",
    "Not yet",
    "Questions",
    "Open",
    "Still open",
    "Left open",
    "Not done",
    "Next",
];

#[derive(Default)]
pub(super) struct Spec {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) kind: String,
    pub(super) summary: String,
    pub(super) order: i64,
    pub(super) model: Option<String>,
    pub(super) decisions: Vec<String>,
    pub(super) words: Vec<String>,
    pub(super) files: Vec<String>,
    pub(super) covers: Vec<String>,
    pub(super) bodies: Vec<String>,
    pub(super) runs: Vec<String>,
    pub(super) policies: Vec<String>,
    pub(super) tests: Vec<String>,
    pub(super) films: Vec<String>,
    pub(super) body: String,
}

pub(super) fn parse_spec(file: &str, src: &str, problems: &mut Vec<String>) -> Spec {
    let stem = file.trim_end_matches(".tour");
    let mut s = Spec {
        id: format!("tour/{stem}"),
        title: stem.to_string(),
        order: i64::MAX,
        ..Spec::default()
    };
    let mut lines = src.lines();
    let list = |v: &str| -> Vec<String> { v.split_whitespace().map(str::to_string).collect() };
    for line in lines.by_ref() {
        if line.trim().is_empty() {
            break;
        }
        let Some((k, v)) = line.split_once(':') else {
            problems.push(format!("{TOUR_DIR}/{file}: not a heading line: {line}"));
            continue;
        };
        let v = v.trim();
        match k.trim() {
            "title" => s.title = v.into(),
            "kind" => s.kind = v.into(),
            "summary" => s.summary = v.into(),
            "order" => s.order = v.parse().unwrap_or(i64::MAX),
            "model" => s.model = Some(format!("tour-{stem}.json")),
            "decisions" => s.decisions = list(v),
            "words" => {
                s.words = v
                    .split(',')
                    .map(|w| w.trim().to_lowercase())
                    .filter(|w| !w.is_empty())
                    .collect()
            }
            "files" => s.files = list(v),
            "covers" => s.covers = list(v),
            "bodies" => s.bodies = list(v),
            "runs" => s.runs = list(v),
            "policies" => s.policies = list(v),
            "tests" => s.tests = list(v),
            "films" => s.films = list(v),
            other => problems.push(format!("{TOUR_DIR}/{file}: no heading {other}")),
        }
    }
    if !["vehicle", "creature", "feature"].contains(&s.kind.as_str()) {
        problems.push(format!(
            "{TOUR_DIR}/{file}: kind is vehicle, creature or feature, not {:?}",
            s.kind
        ));
    }
    s.body = lines.collect::<Vec<_>>().join("\n");
    s
}

// ------------------------------------------------------------------ what the record says

/// A decision's own words, or one of its additions: its heading, its date, its text.
pub(super) struct Part {
    pub(super) title: String,
    pub(super) date: String,
    pub(super) text: String,
}

/// Every decision's parts by its number: an addition written under a later decision's heading but
/// named for an earlier one (`**D-201's addition (…)`) goes to the one it names.
pub(super) fn all_parts(decisions: &[Decision]) -> BTreeMap<u32, Vec<Part>> {
    let mut out: BTreeMap<u32, Vec<Part>> = BTreeMap::new();
    let mut moved: Vec<(u32, Part)> = Vec::new();
    for d in decisions {
        let mut ps = parts_of(d);
        let mut keep = vec![ps.remove(0)];
        for p in ps {
            match named(&p.title) {
                Some(n) if n != d.n && decisions.iter().any(|e| e.n == n) => moved.push((n, p)),
                _ => keep.push(p),
            }
        }
        out.insert(d.n, keep);
    }
    for (n, p) in moved {
        if let Some(v) = out.get_mut(&n) {
            v.push(p);
        }
    }
    // (each decision's additions in the order of their dates, as written where they tie)
    for v in out.values_mut() {
        let first = v.remove(0);
        v.sort_by(|a, b| a.date.cmp(&b.date));
        v.insert(0, first);
    }
    out
}

/// The additions to decision `n` written under another decision's heading, their headings and
/// words run together (for checking a quote of them against `n`).
pub(super) fn filed_elsewhere(decisions: &[Decision], n: u32) -> String {
    let mut out = String::new();
    for (to, p) in decisions
        .iter()
        .filter(|d| d.n != n)
        .flat_map(|d| parts_of(d).into_iter().skip(1))
        .filter_map(|p| named(&p.title).map(|to| (to, p)))
    {
        if to == n {
            out.push_str(&p.title);
            out.push(' ');
            out.push_str(&p.text);
            out.push(' ');
        }
    }
    out
}

/// The decision an addition's heading names as its own (`D-201's addition …`).
fn named(title: &str) -> Option<u32> {
    let r = title.strip_prefix("D-")?;
    let n: String = r.chars().take_while(|c| c.is_ascii_digit()).collect();
    let after = &r[n.len()..];
    (after.starts_with("'s") || after.starts_with("\u{2019}s"))
        .then(|| n.parse().ok())
        .flatten()
}

/// A decision cut into its first words and each addition after them, in order.
pub(super) fn parts_of(d: &Decision) -> Vec<Part> {
    let mut out = vec![Part {
        title: d.title.clone(),
        date: d.date.clone(),
        text: String::new(),
    }];
    for line in d.body.lines() {
        let t = line.trim();
        let head = if let Some(h) = t.strip_prefix("### ") {
            h.to_lowercase()
                .contains("addition")
                .then(|| h.trim().to_string())
        } else if let Some(r) = t.strip_prefix("**") {
            r.find("**")
                .map(|e| &r[..e])
                .filter(|b| b.to_lowercase().contains("addition") && b.len() < 400)
                .map(|b| b.trim().trim_end_matches('.').to_string())
        } else {
            None
        };
        match head {
            Some(h) => {
                let date = first_date(&h).unwrap_or_else(|| d.date.clone());
                let rest = t
                    .strip_prefix("**")
                    .and_then(|r| r.find("**").map(|e| r[e + 2..].to_string()))
                    .unwrap_or_default();
                out.push(Part {
                    title: h,
                    date,
                    text: rest + "\n",
                });
            }
            None => {
                let p = out.last_mut().expect("the decision's own part");
                p.text.push_str(line);
                p.text.push('\n');
            }
        }
    }
    out
}

fn first_date(s: &str) -> Option<String> {
    let b = s.as_bytes();
    (0..b.len().saturating_sub(9)).find_map(|i| {
        let d = &s[i..i + 10];
        looks_dated(d).then(|| d.to_string())
    })
}

/// Every quote of the owner's in a text: each quote opened with `: "` in the sentence after "the
/// owner", and the quotes that follow it in that sentence (`; "…"`, `and "…"`), whole.
pub(super) fn owner_quotes(text: &str) -> Vec<String> {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out: Vec<String> = Vec::new();
    let mut from = 0;
    // the end of the quote opened just before `open`, nested quotes (opened after a space) inside
    let close = |open: usize| -> Option<usize> {
        let mut depth = 1;
        let mut prev = '"';
        for (k, c) in flat[open..].char_indices() {
            if c == '"' {
                if prev == ' ' || prev == '(' {
                    depth += 1;
                } else {
                    depth -= 1;
                    if depth == 0 {
                        return Some(open + k);
                    }
                }
            }
            prev = c;
        }
        None
    };
    while let Some(i) = flat[from..].find("he owner").map(|i| from + i) {
        from = i + 8;
        let ahead = &flat[from..];
        let Some(q) = ahead.find(": \"") else { break };
        if ahead[..q].chars().count() > 250 || ahead[..q].contains(". ") {
            continue;
        }
        let mut open = from + q + 3;
        loop {
            let Some(end) = close(open) else { break };
            let words = flat[open..end].trim();
            if words.chars().count() >= 8 && !out.iter().any(|w| w == words) {
                out.push(words.to_string());
            }
            from = end + 1;
            // another quote straight after, in the same sentence
            let next = flat[from..].find('"');
            match next {
                Some(n)
                    if n <= 40
                        && !flat[from..from + n].contains(". ")
                        && !flat[from..from + n].contains(':')
                        || next.is_some_and(|n| n <= 6) =>
                {
                    open = from + n + 1;
                }
                _ => break,
            }
        }
    }
    out
}

/// A text's sentences, plain (no bold, no list marks), each at most `most` characters.
fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for block in text.split("\n- ").flat_map(|b| b.split("\n\n")) {
        let flat = block
            .replace("**", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let flat = flat.trim_start_matches("- ").to_string();
        let mut rest = flat.as_str();
        while !rest.is_empty() {
            let end = rest.find(". ").map(|i| i + 1).unwrap_or(rest.len());
            out.push(rest[..end].trim().to_string());
            rest = rest[end..].trim_start();
        }
    }
    out
}

fn cut(s: &str, most: usize) -> String {
    if s.chars().count() <= most {
        return s.to_string();
    }
    let c: String = s.chars().take(most).collect();
    let c = c.rsplit_once(' ').map_or(c.as_str(), |(a, _)| a);
    // (a code span cut open is closed, so it renders)
    let ticks = c.matches('`').count();
    format!("{c}{} …", if ticks % 2 == 1 { "`" } else { "" })
}

/// The bullets of a text whose bold opening starts with one of `heads`, each plain, cut.
fn bullets(text: &str, heads: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for block in text.split("\n- ") {
        let b = block.trim_start_matches("- ").trim_start();
        let Some(r) = b.strip_prefix("**") else {
            continue;
        };
        let Some(e) = r.find("**") else { continue };
        let bold = r[..e].trim();
        if heads.iter().any(|h| bold.starts_with(h)) {
            let flat = b.split_whitespace().collect::<Vec<_>>().join(" ");
            out.push(flat);
        }
    }
    out
}

// ------------------------------------------------------------------ the numbers

/// What was found once for every page: training logs, films, worktrees.
#[derive(Default)]
pub(super) struct Facts {
    /// Each training log: its name under `train/runs`, its samples (millions), its minutes.
    pub(super) runs: Vec<(String, f64, f64)>,
    /// The worktrees whose `train/runs` were read.
    pub(super) trees: usize,
    pub(super) films: Value,
    pub(super) git: bool,
}

impl Facts {
    pub(super) fn find(root: &Path) -> Facts {
        let trees = worktrees(root);
        let mut seen: BTreeMap<(String, String), (f64, f64)> = BTreeMap::new();
        for t in &trees {
            let runs = t.join("train/runs");
            for f in logs_under(&runs, 3) {
                let Some((samples, mins, last)) = log_tail(&f) else {
                    continue;
                };
                let name = f
                    .strip_prefix(&runs)
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                seen.insert((name, last), (samples, mins));
            }
        }
        let films = std::fs::read_to_string(root.join(FILMS))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(Value::Null);
        let git = std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["rev-parse", "HEAD"])
            .output()
            .is_ok_and(|o| o.status.success());
        Facts {
            runs: seen.into_iter().map(|((n, _), (s, m))| (n, s, m)).collect(),
            trees: trees.len(),
            films,
            git,
        }
    }
}

/// The repo's worktrees (its own folder first), as git lists them; the folder alone without git.
fn worktrees(root: &Path) -> Vec<PathBuf> {
    let mut out = vec![root.to_path_buf()];
    let listed = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["worktree", "list", "--porcelain"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    for line in listed.lines() {
        if let Some(p) = line.strip_prefix("worktree ") {
            let p = PathBuf::from(p);
            let same = p.canonicalize().ok() == root.canonicalize().ok();
            if !same && p.join("train/runs").is_dir() {
                out.push(p);
            }
        }
    }
    out
}

fn logs_under(dir: &Path, depth: usize) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() && depth > 1 {
            out.extend(logs_under(&p, depth - 1));
        } else if ft.is_file() && p.extension().is_some_and(|x| x == "log") {
            out.push(p);
        }
    }
    out
}

/// A trainer's log (`train/ppo.py`'s lines `it N  0.01M  0.0 min …`): its last line's samples in
/// millions and its minutes, and that line; none for any other log.
pub(super) fn log_tail(path: &Path) -> Option<(f64, f64, String)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut head = vec![0u8; 4096.min(len as usize)];
    f.read_exact(&mut head).ok()?;
    let head = String::from_utf8_lossy(&head);
    if !head.lines().any(|l| l.starts_with("it ")) {
        return None;
    }
    let back = 16384.min(len);
    f.seek(SeekFrom::Start(len - back)).ok()?;
    let mut tail = Vec::new();
    f.read_to_end(&mut tail).ok()?;
    let tail = String::from_utf8_lossy(&tail);
    let last = tail.lines().rev().find(|l| l.starts_with("it "))?;
    let w: Vec<&str> = last.split_whitespace().collect();
    let samples = w.get(2)?.strip_suffix('M')?.parse().ok()?;
    let mins = (*w.get(3)?).parse().ok()?;
    (w.get(4) == Some(&"min")).then(|| (samples, mins, last.to_string()))
}

/// A name against a pattern whose `*` stands for any run of characters.
pub(super) fn glob(pat: &str, name: &str) -> bool {
    let parts: Vec<&str> = pat.split('*').collect();
    if parts.len() == 1 {
        return pat == name;
    }
    let mut at = 0;
    for (i, p) in parts.iter().enumerate() {
        if i == 0 {
            if !name.starts_with(p) {
                return false;
            }
            at = p.len();
        } else if i == parts.len() - 1 {
            return name.len() >= at + p.len() && name[at..].ends_with(p);
        } else {
            match name[at..].find(p) {
                Some(k) => at += k + p.len(),
                None => return false,
            }
        }
    }
    true
}

/// The commits that touched any of `files`: how many, the first's date and the last's.
fn commits(root: &Path, files: &[String]) -> Option<(usize, String, String)> {
    if files.is_empty() {
        return None;
    }
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["log", "--format=%cs", "--"])
        .args(files)
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let text = String::from_utf8_lossy(&out.stdout);
    let dates: Vec<&str> = text.lines().filter(|l| !l.is_empty()).collect();
    Some((
        dates.len(),
        dates.last().unwrap_or(&"").to_string(),
        dates.first().unwrap_or(&"").to_string(),
    ))
}

/// The tests in a file (`#[test]`) and how many of them are measures run by hand (`#[ignore]`); a
/// scenario file is one.
fn tests_in(root: &Path, file: &str) -> (usize, usize) {
    // (a scenario of gmat's is one test, D-14)
    if file.ends_with(".toml") {
        return (1, 0);
    }
    let text = std::fs::read_to_string(root.join(file)).unwrap_or_default();
    let tests = text.matches("#[test]").count();
    let ignored = text.matches("#[ignore").count();
    (tests, ignored.min(tests))
}

fn num(n: f64) -> String {
    if n >= 100.0 {
        let s = format!("{}", n.round() as i64);
        let mut o = String::new();
        for (i, c) in s.chars().enumerate() {
            if i > 0 && (s.len() - i) % 3 == 0 {
                o.push(',');
            }
            o.push(c);
        }
        o
    } else if n >= 10.0 {
        format!("{n:.0}")
    } else {
        format!("{n:.1}")
    }
}

// ------------------------------------------------------------------ the page

/// The made part of a tour page (after its hand-written words), and its numbers for the index.
pub(super) fn made(
    s: &Spec,
    decisions: &[Decision],
    all: &BTreeMap<u32, Vec<Part>>,
    root: &Path,
    facts: &Facts,
    ctx: &Ctx,
    sink: &mut Sink,
) -> (String, Value) {
    let mut h = String::new();
    let mine: Vec<&Decision> = {
        let mut v: Vec<&Decision> = s
            .decisions
            .iter()
            .filter_map(|w| {
                let n = decision_id(w);
                let d = n.and_then(|n| decisions.iter().find(|d| d.n == n));
                if d.is_none() {
                    sink.problems.push(format!("{}: no decision {w}", s.id));
                }
                d
            })
            .collect();
        v.sort_by(|a, b| (a.date.as_str(), a.n).cmp(&(b.date.as_str(), b.n)));
        v.dedup_by_key(|d| d.n);
        v
    };
    let parts: Vec<(&Decision, &Vec<Part>)> = mine
        .iter()
        .filter_map(|d| all.get(&d.n).map(|p| (*d, p)))
        .collect();
    let additions: usize = parts.iter().map(|(_, p)| p.len() - 1).sum();
    let named = if s.words.is_empty() {
        0
    } else {
        decisions
            .iter()
            .filter(|d| {
                let t = format!("{} {}", d.title, d.body).to_lowercase();
                s.words.iter().any(|w| has_word(&t, w))
            })
            .count()
    };
    for f in s.files.iter().chain(&s.tests) {
        let safe = !f.contains("..") && !f.starts_with('/');
        if !safe || !root.join(f).exists() {
            sink.problems.push(format!("{}: no file {f}", s.id));
        }
    }
    for p in &s.policies {
        if !root.join("policies").join(p).is_dir() {
            sink.problems.push(format!("{}: no policies/{p}", s.id));
        }
    }

    // ---- the ballpark numbers
    let git = if facts.git {
        commits(root, &s.files)
    } else {
        None
    };
    let runs: Vec<&(String, f64, f64)> = facts
        .runs
        .iter()
        .filter(|(n, ..)| s.runs.iter().any(|p| glob(p, n)))
        .collect();
    let samples: f64 = runs.iter().map(|r| r.1).sum();
    let hours: f64 = runs.iter().map(|r| r.2).sum::<f64>() / 60.0;
    let kept: usize = s
        .policies
        .iter()
        .map(|p| files_in(root, &format!("policies/{p}"), "gmpl").len())
        .sum();
    let (tests, measures) = s
        .tests
        .iter()
        .map(|f| tests_in(root, f))
        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    // (the films the record names for this thing: in a part of its decisions that names it by one of
    // its words, or by a path its own films' patterns match; a film of another thing named in a
    // shared decision is not its)
    let film_names: BTreeSet<String> = parts
        .iter()
        .flat_map(|(_, ps)| ps.iter())
        .flat_map(|p| {
            let low = format!("{} {}", p.title, p.text).to_lowercase();
            let about = s.words.iter().any(|w| has_word(&low, w));
            film_paths(&p.text)
                .into_iter()
                .filter(move |f| about || s.films.iter().any(|g| glob(g, f)))
                .map(|f| f.rsplit('/').next().unwrap_or(&f).to_string())
                .collect::<Vec<_>>()
        })
        .collect();
    let films = &facts.films["pages"][&s.id];
    let found = films["found"].as_u64().unwrap_or(0);
    let shown: Vec<&Value> = films["films"]
        .as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default();

    h.push_str("<h2>Ballpark numbers</h2><div class=\"tw\"><table class=\"kv stats\"><tbody>");
    let row = |h: &mut String, k: &str, v: String| {
        h.push_str(&format!("<tr><th>{k}</th><td>{v}</td></tr>"));
    };
    row(
        &mut h,
        "Revisions",
        format!(
            "{} decision{} and {} addition{} to {}",
            mine.len(),
            if mine.len() == 1 { "" } else { "s" },
            additions,
            if additions == 1 { "" } else { "s" },
            if mine.len() == 1 { "it" } else { "them" }
        ),
    );
    if !s.words.is_empty() {
        row(
            &mut h,
            "Named in",
            format!(
                "{named} of the record's {} decisions (by the words {})",
                decisions.len(),
                s.words
                    .iter()
                    .map(|w| format!("“{}”", esc(w)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
    }
    row(
        &mut h,
        "Commits",
        match &git {
            Some((n, first, last)) if *n > 0 => {
                format!("{n} touching its files, {} to {}", esc(first), esc(last))
            }
            Some(_) => "none found touching its files".into(),
            None if s.files.is_empty() => "no files named".into(),
            None => "not counted (no git here)".into(),
        },
    );
    row(
        &mut h,
        "Training",
        if runs.is_empty() && s.runs.is_empty() {
            "none: nothing learned (hand-written controllers and physics)".into()
        } else if runs.is_empty() {
            "no trainer's log found on the machine that made this page".into()
        } else {
            format!(
                "about {} run{}, {} M samples, {} hours of training",
                runs.len(),
                if runs.len() == 1 { "" } else { "s" },
                num(samples),
                num(hours)
            )
        },
    );
    if !s.policies.is_empty() {
        row(
            &mut h,
            "Brains kept",
            format!(
                "{kept} policy file{} in {}",
                if kept == 1 { "" } else { "s" },
                s.policies
                    .iter()
                    .map(|p| format!("<code>policies/{}</code>", esc(p)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
    }
    row(
        &mut h,
        "Tests",
        if s.tests.is_empty() {
            "none named".into()
        } else {
            format!(
                "{tests} in {} ({measures} of them measures run by hand): {}",
                if s.tests.len() == 1 {
                    "one file".to_string()
                } else {
                    format!("{} files", s.tests.len())
                },
                s.tests
                    .iter()
                    .map(|t| format!("<code>{}</code>", esc(t)))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        },
    );
    row(
        &mut h,
        "Films",
        format!(
            "{} named in the record{}; {}",
            film_names.len(),
            if film_names.is_empty() {
                String::new()
            } else {
                format!(
                    " ({})",
                    film_names
                        .iter()
                        .take(12)
                        .map(|f| format!("<code>{}</code>", esc(f)))
                        .collect::<Vec<_>>()
                        .join(", ")
                        + if film_names.len() > 12 { ", …" } else { "" }
                )
            },
            if facts.films.is_null() {
                "the films on disk not looked for here".to_string()
            } else {
                format!("{found} found on disk, {} copied small below", shown.len())
            }
        ),
    );
    h.push_str("</tbody></table></div>");
    h.push_str(&format!(
        "<p class=\"cap\">Ballpark, and how each was counted: revisions are the decisions this page names and the additions written under them; commits are <code>git log</code> over the files it names, so a commit that changed one line of a shared file counts; training is every trainer's log (<code>train/ppo.py</code>'s) found under <code>train/runs</code> in {} worktree{} of this repo whose name matches, its last line's samples and minutes, so a run copied, resumed or stopped early counts as it stands and a run whose log is gone does not count at all; tests are the <code>#[test]</code>s in the files named, whole files, so a file shared with other things counts whole. Uncertain throughout: nothing here is measured, it is counted.</p>",
        facts.trees,
        if facts.trees == 1 { "" } else { "s" }
    ));
    if !runs.is_empty() {
        h.push_str("<details><summary>The training logs counted</summary><ul class=\"runs\">");
        for r in &runs {
            h.push_str(&format!(
                "<li><code>train/runs/{}</code>: {} M samples, {} min</li>",
                esc(&r.0),
                num(r.1),
                num(r.2)
            ));
        }
        h.push_str("</ul></details>");
    }

    // ---- films
    if !shown.is_empty() {
        h.push_str("<h2>Films</h2><div class=\"films\">");
        for f in &shown {
            let file = f["file"].as_str().unwrap_or("");
            let from = f["from"].as_str().unwrap_or("");
            let kb = f["kb"].as_u64().unwrap_or(0);
            h.push_str(&format!(
                "<figure><video data-src=\"{}\" controls muted playsinline preload=\"none\"></video><figcaption><code>{}</code> · {} kB</figcaption></figure>",
                esc(file),
                esc(from),
                kb
            ));
        }
        h.push_str("</div>");
    }

    // ---- the record, in order
    h.push_str("<h2>The record, in order</h2><ol class=\"chron\">");
    for (d, ps) in &parts {
        sink.links.insert(d.id.clone());
        h.push_str(&format!(
            "<li><p class=\"ch-head\"><a class=\"d\" href=\"#/{0}\">{0}</a> <span class=\"ch-date\">{1}</span> {2}</p>",
            d.id,
            esc(&d.date),
            inline(&d.title, ctx, None, sink)
        ));
        let own = owner_quotes(&ps[0].text);
        quotes(&mut h, &own, ctx, sink);
        if ps.len() > 1 {
            h.push_str("<ol class=\"adds\">");
            for p in &ps[1..] {
                h.push_str(&format!(
                    "<li><span class=\"ch-date\">{}</span> {}",
                    esc(&p.date),
                    inline(&cut(&p.title, 420), ctx, None, sink)
                ));
                quotes(&mut h, &owner_quotes(&p.text), ctx, sink);
                h.push_str("</li>");
            }
            h.push_str("</ol>");
        }
        h.push_str("</li>");
    }
    h.push_str("</ol>");

    // ---- tried and dropped, measured, open
    let mut dropped = Vec::new();
    let mut measured = Vec::new();
    let mut open = Vec::new();
    for (d, ps) in &parts {
        for p in ps.iter() {
            for sen in sentences(&p.text) {
                let low = sen.to_lowercase();
                if DROPPED.iter().any(|w| low.contains(w)) && sen.len() > 30 {
                    dropped.push((d.id.clone(), cut(&sen, 360)));
                }
            }
            for b in bullets(&p.text, &["Measured"]) {
                measured.push((d.id.clone(), cut(&b, 420)));
            }
            for b in bullets(&p.text, &OPEN) {
                open.push((d.id.clone(), cut(&b, 420)));
            }
        }
    }
    let mut list =
        |h: &mut String, title: &str, items: &[(String, String)], most: usize, none: &str| {
            h.push_str(&format!("<h2>{title}</h2>"));
            if items.is_empty() {
                h.push_str(&format!("<p class=\"empty\">{none}</p>"));
                return;
            }
            h.push_str("<ul class=\"from-record\">");
            for (id, t) in items.iter().take(most) {
                sink.links.insert(id.clone());
                h.push_str(&format!(
                    "<li><a class=\"d\" href=\"#/{id}\">{id}</a> {}</li>",
                    inline(t, ctx, None, sink)
                ));
            }
            h.push_str("</ul>");
            if items.len() > most {
                h.push_str(&format!(
                    "<p class=\"cap\">{} more in the decisions above.</p>",
                    items.len() - most
                ));
            }
        };
    list(
        &mut h,
        "Tried, dropped, held back",
        &dropped,
        12,
        "The record names nothing tried and dropped in these decisions.",
    );
    list(
        &mut h,
        "Measured",
        &measured,
        8,
        "No bullet in these decisions opens with Measured.",
    );
    list(
        &mut h,
        "Still open",
        &open,
        8,
        "No bullet in these decisions is marked as open, for the owner or not yet done.",
    );
    let stats = json!({
        "decisions": mine.len(),
        "additions": additions,
        "commits": git.as_ref().map(|g| g.0),
        "runs": runs.len(),
        "hours": (hours * 10.0).round() / 10.0,
        "tests": tests,
        "films": found,
    });
    (h, stats)
}

fn quotes(h: &mut String, qs: &[String], ctx: &Ctx, sink: &mut Sink) {
    if qs.is_empty() {
        return;
    }
    h.push_str("<div class=\"owner\">");
    for q in qs.iter().take(6) {
        h.push_str(&format!(
            "<blockquote>“{}”</blockquote>",
            inline(&cut(q, 480), ctx, None, sink)
        ));
    }
    if qs.len() > 6 {
        h.push_str(&format!(
            "<p class=\"cap\">and {} more of his words in the decision</p>",
            qs.len() - 6
        ));
    }
    h.push_str("</div>");
}

pub(super) fn mp4s(text: &str) -> Vec<String> {
    film_paths(text)
        .into_iter()
        .map(|w| w.rsplit('/').next().unwrap_or(&w).to_string())
        .collect()
}

/// The films a text names, each as written (a path or a bare name).
fn film_paths(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for w in text.split(|c: char| c.is_whitespace() || "`(),;\"'".contains(c)) {
        let w = w.trim_end_matches(['.', ':']);
        if w.ends_with(".mp4") && w.len() > 4 {
            out.push(w.to_string());
        }
    }
    out
}

pub(super) fn has_word(text: &str, w: &str) -> bool {
    let mut from = 0;
    while let Some(i) = text[from..].find(w) {
        let a = from + i;
        let b = a + w.len();
        let before = text[..a].chars().next_back();
        let after = text[b..].chars().next();
        if !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric) {
            return true;
        }
        from = a + w.len().max(1);
    }
    false
}

/// What every tour page together must cover: every vehicle file, every body and brain, every
/// creature's code.
pub(super) fn coverage(root: &Path, specs: &[Spec], problems: &mut Vec<String>) {
    let covered: BTreeSet<&str> = specs
        .iter()
        .flat_map(|s| s.covers.iter())
        .map(String::as_str)
        .collect();
    for f in files_in(root, "vehicles", "toml") {
        let stem = f.trim_end_matches(".toml");
        if !covered.contains(stem) {
            problems.push(format!(
                "tour: vehicles/{f} is on no tour page (a page's covers: names it)"
            ));
        }
    }
    for c in &covered {
        if !root.join(format!("vehicles/{c}.toml")).exists() {
            problems.push(format!("tour: covers {c}, which is no vehicle file"));
        }
    }
    let bodies: BTreeSet<&str> = specs
        .iter()
        .flat_map(|s| s.bodies.iter())
        .map(String::as_str)
        .collect();
    let mut all: BTreeSet<String> = files_in(root, "bodies", "gmbd")
        .into_iter()
        .map(|f| f.trim_end_matches(".gmbd").to_string())
        .collect();
    if let Ok(dirs) = std::fs::read_dir(root.join("policies")) {
        for d in dirs.flatten() {
            if d.path().is_dir() {
                all.insert(d.file_name().to_string_lossy().into_owned());
            }
        }
    }
    for b in &all {
        if !bodies.contains(b.as_str()) {
            problems.push(format!(
                "tour: the body or brain {b} is on no tour page (a page's bodies: names it)"
            ));
        }
    }
    for b in &bodies {
        if !all.contains(*b) {
            problems.push(format!("tour: bodies names {b}, which is no body or brain"));
        }
    }
    for f in CREATURE_FILES {
        let on = specs
            .iter()
            .any(|s| s.kind == "creature" && s.files.iter().any(|x| x == f));
        if !on {
            problems.push(format!("tour: {f} is no creature page's file"));
        }
    }
}
