//! The lab's wiki (D-73): everything in the game, from the repo's own words. Reads
//! `decisions.md`, the READMEs and `docs/`, the vehicle files, the thing files, the bodies, the
//! brains and their policies, the replay manifest, the game page's own help line, and the hand-written topic
//! pages in `demo/wiki/pages/*.wiki`, and writes `demo/wiki/data.json`, which the page
//! `demo/wiki/index.html` (served at `/lab/`) shows. `scripts/deploy.sh` runs it before each
//! release, so the lab says what the repo says on the day it was deployed.
//!
//! ```text
//! cargo run --release -p lab --bin wiki              # writes demo/wiki/data.json
//! cargo run --release -p lab --bin wiki -- --check   # writes nothing; exits 1 on any problem
//! ```
//!
//! A topic page is the markdown the decisions are written in (paragraphs, `-` lists, tables,
//! `##` headings, code), its first lines `key: value` (title, order, nav, summary) up to a blank
//! line, and four things more, each checked here so the page cannot drift from its sources
//! (rule 6):
//! - `"words" [D-36]` quotes that decision: the words must stand in it (whitespace, backticks
//!   and asterisks aside; `…` joins pieces that must stand in that order). `[file:PATH]` in
//!   place of the decision quotes a file of the repo. Every `"` on a topic page opens a quote,
//!   and every quote needs its source.
//! - `[D-36]`, or a bare D-36, links the decision, which must exist.
//! - `[[id]]` or `[[id|words]]` links another page of the wiki, which must exist.
//! - `{{directive}}` alone on a line puts in something made from the sources (`directive`).
//!
//! A number (a word of digits alone) anywhere else on a topic page is a problem: numbers come
//! inside quotes, from their source, with its decision.

use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[path = "wiki/tour.rs"]
mod tour;

/// What this writes, against the repo's root; the page fetches it as `wiki/data.json`.
const OUT: &str = "demo/wiki/data.json";
/// The hand-written pages.
const TOPICS: &str = "demo/wiki/pages";
/// The markdown files that become pages as they are.
const SOURCES: [&str; 10] = [
    "README.md",
    "AGENTS.md",
    "docs/learned-motion.md",
    "docs/jolt-spike.md",
    "docs/climb.md",
    "bodies/README.md",
    "clips/README.md",
    "vehicles/README.md",
    "things/README.md",
    "scenarios/README.md",
];
/// The game page, whose help (on its pause screen) the controls page shows.
const GAME_PAGE: &str = "crates/play/web/index.html";
/// The replays' list (written by `lab demo` and `gmat run`).
const MANIFEST: &str = "demo/replays/manifest.json";

// Placeholders for finished HTML inside text still being worked on (private-use characters).
const HOLD_OPEN: char = '\u{E000}';
const HOLD_CLOSE: char = '\u{E001}';

fn main() {
    let mut args = std::env::args().skip(1);
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = None;
    let mut check = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--check" => check = true,
            "--root" => root = PathBuf::from(args.next().unwrap_or_default()),
            "--out" => out = args.next().map(PathBuf::from),
            _ => {
                eprintln!("usage: wiki [--check] [--root REPO] [--out FILE]");
                std::process::exit(2);
            }
        }
    }
    let root = root.canonicalize().unwrap_or(root);
    let wiki = build(&root);
    for p in &wiki.problems {
        eprintln!("wiki: {p}");
    }
    if check {
        println!(
            "wiki: {} pages, {} problems",
            wiki.pages.len(),
            wiki.problems.len()
        );
        std::process::exit(if wiki.problems.is_empty() { 0 } else { 1 });
    }
    let out = out.unwrap_or_else(|| root.join(OUT));
    let text = wiki.json().to_string();
    // written whole: a page loading meanwhile reads the old one or the new one
    let tmp = out.with_extension("json.new");
    let wrote = std::fs::write(&tmp, &text).and_then(|_| std::fs::rename(&tmp, &out));
    if let Err(e) = wrote {
        eprintln!("wiki: cannot write {}: {e}", out.display());
        std::process::exit(1);
    }
    println!(
        "wiki: {} pages ({} kB), {} problems, to {}",
        wiki.pages.len(),
        text.len() / 1000,
        wiki.problems.len(),
        out.display()
    );
}

/// One page of the wiki.
#[derive(Default)]
struct Page {
    id: String,
    title: String,
    /// topic, decision, source, vehicle, thing or body
    kind: &'static str,
    summary: String,
    html: String,
    /// The repo file it was made from.
    source: String,
    date: String,
    who: String,
    /// A topic's place in the menu, and its label there.
    order: Option<i64>,
    nav: String,
    /// A decision's first words of the owner's.
    quote: String,
}

struct Wiki {
    pages: Vec<Page>,
    /// The tour in its order (D-210): each page's id, title, kind and model file.
    tour: Vec<Value>,
    /// For each page, the pages that link to it.
    cited_by: BTreeMap<String, BTreeSet<String>>,
    problems: Vec<String>,
    commit: String,
}

impl Wiki {
    fn json(&self) -> Value {
        let mut nav: Vec<&Page> = self.pages.iter().filter(|p| p.order.is_some()).collect();
        nav.sort_by_key(|p| p.order);
        let pages: Vec<Value> = self
            .pages
            .iter()
            .map(|p| {
                let mut v = json!({"id": p.id, "title": p.title, "kind": p.kind, "html": p.html});
                for (k, s) in [
                    ("summary", &p.summary),
                    ("source", &p.source),
                    ("date", &p.date),
                    ("who", &p.who),
                    ("nav", &p.nav),
                    ("quote", &p.quote),
                ] {
                    if !s.is_empty() {
                        v[k] = json!(s);
                    }
                }
                if let Some(by) = self.cited_by.get(&p.id) {
                    v["cited_by"] = json!(by.iter().collect::<Vec<_>>());
                }
                v
            })
            .collect();
        json!({
            "commit": self.commit,
            "made_by": "cargo run --release -p lab --bin wiki",
            "nav": nav.iter().map(|p| &p.id).collect::<Vec<_>>(),
            "tour": self.tour,
            "problems": self.problems,
            "pages": pages,
        })
    }
}

/// What a page is rendered against: what exists to link to and quote from.
struct Ctx {
    root: PathBuf,
    /// Each decision by number: its id as written ("D-01") and its words, normalised.
    decisions: BTreeMap<u32, (String, String)>,
    /// Every page's title by id.
    titles: BTreeMap<String, String>,
    /// Repo paths that have a page, and the page.
    paths: BTreeMap<String, String>,
    /// Files read for quotes, normalised.
    files: RefCell<HashMap<String, Option<String>>>,
}

/// What rendering found: problems, decisions cited, pages linked.
#[derive(Default)]
struct Sink {
    problems: Vec<String>,
    links: BTreeSet<String>,
}

/// A topic page's rendering: its name for problems, and its directives.
struct Strict<'a> {
    page: &'a str,
    directive: &'a dyn Fn(&str, &mut Sink) -> Option<String>,
}

fn build(root: &Path) -> Wiki {
    let mut problems = Vec::new();
    let read = |p: &str, problems: &mut Vec<String>| match std::fs::read_to_string(root.join(p)) {
        Ok(s) => s,
        Err(e) => {
            problems.push(format!("cannot read {p}: {e}"));
            String::new()
        }
    };

    // ---- what there is
    let decisions = parse_decisions(&read("decisions.md", &mut problems));
    let mut topics = Vec::new();
    for path in files_in(root, TOPICS, "wiki") {
        let rel = format!("{TOPICS}/{path}");
        topics.push(parse_topic(
            &path,
            &read(&rel, &mut problems),
            &mut problems,
        ));
    }
    // the tour's pages (D-210), in their order
    let mut specs = Vec::new();
    for path in files_in(root, tour::TOUR_DIR, "tour") {
        let rel = format!("{}/{path}", tour::TOUR_DIR);
        specs.push(tour::parse_spec(
            &path,
            &read(&rel, &mut problems),
            &mut problems,
        ));
    }
    specs.sort_by(|a, b| (a.order, &a.title).cmp(&(b.order, &b.title)));
    let vehicles: Vec<(String, Toml)> = files_in(root, "vehicles", "toml")
        .into_iter()
        .map(|f| {
            let t = Toml::parse(&read(&format!("vehicles/{f}"), &mut problems));
            (f.trim_end_matches(".toml").to_string(), t)
        })
        .collect();
    // the thing files (D-127), each a page as a vehicle's is
    let things: Vec<(String, Toml)> = files_in(root, "things", "toml")
        .into_iter()
        .map(|f| {
            let t = Toml::parse(&read(&format!("things/{f}"), &mut problems));
            (f.trim_end_matches(".toml").to_string(), t)
        })
        .collect();
    let mut bodies: BTreeSet<String> = files_in(root, "bodies", "gmbd")
        .into_iter()
        .map(|f| f.trim_end_matches(".gmbd").to_string())
        .collect();
    if let Ok(dirs) = std::fs::read_dir(root.join("policies")) {
        for d in dirs.flatten() {
            if d.path().is_dir() {
                bodies.insert(d.file_name().to_string_lossy().into_owned());
            }
        }
    }
    let sources: Vec<(&str, String)> = SOURCES
        .iter()
        .filter(|p| root.join(p).exists())
        .map(|p| (*p, read(p, &mut problems)))
        .collect();

    // ---- every page's id and title first, so any page can link any other
    let mut ctx = Ctx {
        root: root.to_path_buf(),
        decisions: BTreeMap::new(),
        titles: BTreeMap::new(),
        paths: BTreeMap::new(),
        files: RefCell::new(HashMap::new()),
    };
    for d in &decisions {
        // (with its additions written under a later decision's heading, D-210: quoted as its own)
        let elsewhere: String = tour::filed_elsewhere(&decisions, d.n);
        let words = norm(&format!("{} {} {elsewhere}", d.title, d.body));
        if ctx.decisions.insert(d.n, (d.id.clone(), words)).is_some() {
            problems.push(format!("decisions.md: {} twice", d.id));
        }
        ctx.titles.insert(d.id.clone(), d.title.clone());
    }
    ctx.paths.insert("decisions.md".into(), "story".into());
    for t in &topics {
        ctx.titles.insert(t.id.clone(), t.title.clone());
    }
    for s in &specs {
        if ctx.titles.insert(s.id.clone(), s.title.clone()).is_some() {
            problems.push(format!("{}: twice", s.id));
        }
    }
    for (path, text) in &sources {
        ctx.titles
            .insert(path.to_string(), first_heading(text, path));
        ctx.paths.insert(path.to_string(), path.to_string());
    }
    for (stem, t) in &vehicles {
        let id = format!("vehicle/{stem}");
        ctx.titles.insert(id.clone(), vehicle_title(stem, t));
        ctx.paths.insert(format!("vehicles/{stem}.toml"), id);
    }
    for (stem, t) in &things {
        let id = format!("thing/{stem}");
        ctx.titles.insert(id.clone(), vehicle_title(stem, t));
        ctx.paths.insert(format!("things/{stem}.toml"), id);
    }
    for b in &bodies {
        let id = format!("body/{b}");
        ctx.titles.insert(id.clone(), b.clone());
        ctx.paths.insert(format!("bodies/{b}.gmbd"), id.clone());
        ctx.paths
            .insert(format!("policies/{b}/brain.toml"), id.clone());
        ctx.paths.insert(format!("policies/{b}/"), id.clone());
        ctx.paths.insert(format!("policies/{b}"), id);
    }

    // ---- the pages
    let mut pages = Vec::new();
    let mut links: Vec<(String, BTreeSet<String>)> = Vec::new();
    let mut sink = Sink::default();

    for (i, d) in decisions.iter().enumerate() {
        let mut s = Sink::default();
        let mut html = md(&d.body, 1, &ctx, None, &mut s);
        let prev = i.checked_sub(1).map(|j| &decisions[j]);
        let next = decisions.get(i + 1);
        html.push_str("<nav class=\"pn\">");
        if let Some(p) = prev {
            html.push_str(&format!(
                "<a href=\"#/{0}\">← {0} {1}</a>",
                p.id,
                esc(&p.title)
            ));
        }
        if let Some(n) = next {
            html.push_str(&format!(
                "<a href=\"#/{0}\">{0} {1} →</a>",
                n.id,
                esc(&n.title)
            ));
        }
        html.push_str("</nav>");
        links.push((d.id.clone(), std::mem::take(&mut s.links)));
        sink.problems.extend(s.problems);
        pages.push(Page {
            id: d.id.clone(),
            title: d.title.clone(),
            kind: "decision",
            summary: d.quote.clone().unwrap_or_default(),
            html,
            source: "decisions.md".into(),
            date: d.date.clone(),
            who: d.who.clone(),
            quote: d.quote.clone().unwrap_or_default(),
            ..Page::default()
        });
    }

    for (path, text) in &sources {
        let mut s = Sink::default();
        let body = strip_first_heading(text);
        let html = md(body, 1, &ctx, None, &mut s);
        links.push((path.to_string(), std::mem::take(&mut s.links)));
        sink.problems.extend(s.problems);
        pages.push(Page {
            id: path.to_string(),
            title: first_heading(text, path),
            kind: "source",
            summary: first_sentence(body),
            html,
            source: path.to_string(),
            ..Page::default()
        });
    }

    // (each vehicle file's and body's tour page, D-210, named at the top of its data page)
    let tour_of = |covers: &dyn Fn(&tour::Spec) -> bool, s: &mut Sink| -> String {
        match specs.iter().find(|x| covers(x)) {
            Some(x) => {
                s.links.insert(x.id.clone());
                format!(
                    "<p class=\"lede\">Behind the scenes: <a href=\"#/{}\">{}</a>, its story from the record and its model turning, on the tour.</p>",
                    esc(&x.id),
                    esc(&x.title)
                )
            }
            None => String::new(),
        }
    };
    for (stem, t) in &vehicles {
        let mut s = Sink::default();
        let html = tour_of(&|x: &tour::Spec| x.covers.iter().any(|c| c == stem), &mut s)
            + &vehicle_page(t, &ctx, &mut s);
        let id = format!("vehicle/{stem}");
        links.push((id.clone(), std::mem::take(&mut s.links)));
        sink.problems.extend(s.problems);
        pages.push(Page {
            id: id.clone(),
            title: ctx.titles[&id].clone(),
            kind: "vehicle",
            summary: t.get("", "about").map(unquote).unwrap_or_default(),
            html,
            source: format!("vehicles/{stem}.toml"),
            ..Page::default()
        });
    }

    for (stem, t) in &things {
        let mut s = Sink::default();
        let html = thing_page(t, &ctx, &mut s);
        let id = format!("thing/{stem}");
        links.push((id.clone(), std::mem::take(&mut s.links)));
        sink.problems.extend(s.problems);
        pages.push(Page {
            id: id.clone(),
            title: ctx.titles[&id].clone(),
            kind: "thing",
            summary: t.get("", "about").map(unquote).unwrap_or_default(),
            html,
            source: format!("things/{stem}.toml"),
            ..Page::default()
        });
    }

    let readme = read("bodies/README.md", &mut problems);
    let rows = table_rows(&readme);
    let manifest: Value = std::fs::read_to_string(root.join(MANIFEST))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let mut body_rows = Vec::new();
    for b in &bodies {
        let mut s = Sink::default();
        let (html, summary) = body_page(b, &rows, &manifest, &ctx, &mut s);
        let html = tour_of(&|x: &tour::Spec| x.bodies.iter().any(|c| c == b), &mut s) + &html;
        let id = format!("body/{b}");
        body_rows.push((id.clone(), b.clone(), summary.clone()));
        links.push((id.clone(), std::mem::take(&mut s.links)));
        sink.problems.extend(s.problems);
        pages.push(Page {
            id,
            title: b.clone(),
            kind: "body",
            summary,
            html,
            source: if root.join(format!("bodies/{b}.gmbd")).exists() {
                format!("bodies/{b}.gmbd")
            } else {
                format!("policies/{b}/")
            },
            ..Page::default()
        });
    }

    // ---- the directives' pieces, then the topic pages
    let help = game_help(&read(GAME_PAGE, &mut problems));
    let mut nav: Vec<&Topic> = topics.iter().filter(|t| t.order.is_some()).collect();
    nav.sort_by_key(|t| t.order);
    let topic_cards = {
        let mut h = String::from("<div class=\"cards\">");
        for t in nav.iter().filter(|t| t.id != "home") {
            h.push_str(&format!(
                "<a class=\"card\" href=\"#/{}\"><b>{}</b><small>{}</small></a>",
                t.id,
                esc(&t.title),
                esc(&t.summary)
            ));
        }
        h + "</div>"
    };
    let timeline = timeline_html(&decisions);
    let vehicle_table = {
        let mut h = String::from(
            "<div class=\"tw\"><table><thead><tr><th>file</th><th>what its file says it is</th></tr></thead><tbody>",
        );
        for (stem, t) in &vehicles {
            h.push_str(&format!(
                "<tr><td><a href=\"#/vehicle/{stem}\">{}</a><br><code>vehicles/{stem}.toml</code></td><td>{}</td></tr>",
                esc(&vehicle_title(stem, t)),
                esc(&t.get("", "about").map(unquote).unwrap_or_default())
            ));
        }
        h + "</tbody></table></div>"
    };
    let thing_table = {
        let mut h = String::from(
            "<div class=\"tw\"><table><thead><tr><th>file</th><th>what its file says it is</th></tr></thead><tbody>",
        );
        for (stem, t) in &things {
            h.push_str(&format!(
                "<tr><td><a href=\"#/thing/{stem}\">{}</a><br><code>things/{stem}.toml</code></td><td>{}</td></tr>",
                esc(&vehicle_title(stem, t)),
                esc(&t.get("", "about").map(unquote).unwrap_or_default())
            ));
        }
        h + "</tbody></table></div>"
    };
    let body_table = {
        let mut h = String::from(
            "<div class=\"tw\"><table><thead><tr><th>body</th><th>what it is</th></tr></thead><tbody>",
        );
        for (id, b, summary) in &body_rows {
            h.push_str(&format!(
                "<tr><td><a href=\"#/{id}\">{}</a></td><td>{}</td></tr>",
                esc(b),
                esc(summary)
            ));
        }
        h + "</tbody></table></div>"
    };
    let source_list = {
        let mut h = String::from("<ul class=\"srcs\">");
        for (path, text) in &sources {
            h.push_str(&format!(
                "<li><a href=\"#/{path}\"><code>{path}</code></a> {}</li>",
                esc(&first_heading(text, path))
            ));
        }
        h + "</ul>"
    };
    // the tour's index (D-210): its pages by kind, each a card
    let tour_cards = {
        let mut h = match specs.first() {
            Some(f) => format!(
                "<p><a class=\"tour-start\" href=\"#/{}\">Start the tour: {} of them, then the props →</a></p>",
                esc(&f.id),
                specs.len()
            ),
            None => String::new(),
        };
        for (kind, title) in [
            ("vehicle", "Vehicles"),
            ("creature", "Creatures"),
            ("feature", "Abilities and features"),
        ] {
            let of: Vec<&tour::Spec> = specs.iter().filter(|s| s.kind == kind).collect();
            if of.is_empty() {
                continue;
            }
            h.push_str(&format!("<h2>{title}</h2><div class=\"cards tour-cards\">"));
            for s in of {
                h.push_str(&format!(
                    "<a class=\"card\" href=\"#/{}\"><b>{}</b><small>{}</small></a>",
                    esc(&s.id),
                    esc(&s.title),
                    esc(&s.summary)
                ));
            }
            h.push_str("</div>");
        }
        h + "<h2>Props</h2><div class=\"tour-props\"></div>"
    };
    let directive = |line: &str, s: &mut Sink| -> Option<String> {
        let mut words = line.split_whitespace();
        let name = words.next()?;
        Some(match name {
            "topics" => topic_cards.clone(),
            "timeline" => timeline.clone(),
            "vehicles" => vehicle_table.clone(),
            "things" => thing_table.clone(),
            "bodies" => body_table.clone(),
            "sources" => source_list.clone(),
            "player" => "<div class=\"player-slot\"></div>".into(),
            "tour" => tour_cards.clone(),
            "world-settings" => "<div class=\"world-settings\"></div>".into(),
            "live-stats" => "<div class=\"live-stats\"></div>".into(),
            "lab-reports" => "<div class=\"lab-reports\"></div>".into(),
            "game-help" => match &help {
                Ok(h) => h.clone(),
                Err(e) => {
                    s.problems.push(format!("{GAME_PAGE}: {e}"));
                    format!("<p class=\"broken\">{}</p>", esc(e))
                }
            },
            "decisions" => {
                let mut h = String::from("<ul class=\"dlist\">");
                for w in words {
                    match decision_id(w).and_then(|n| ctx.decisions.get(&n)) {
                        Some((id, _)) => {
                            s.links.insert(id.clone());
                            h.push_str(&format!(
                                "<li><a class=\"d\" href=\"#/{id}\">{id}</a> <a href=\"#/{id}\">{}</a></li>",
                                esc(&ctx.titles[id])
                            ));
                        }
                        None => s.problems.push(format!("{{{{decisions}}}}: no {w}")),
                    }
                }
                h + "</ul>"
            }
            _ => return None,
        })
    };
    for t in &topics {
        let mut s = Sink::default();
        let strict = Strict {
            page: &t.id,
            directive: &directive,
        };
        let html = md(&t.body, 0, &ctx, Some(&strict), &mut s);
        links.push((t.id.clone(), std::mem::take(&mut s.links)));
        sink.problems.extend(s.problems);
        pages.push(Page {
            id: t.id.clone(),
            title: t.title.clone(),
            kind: "topic",
            summary: t.summary.clone(),
            html,
            source: format!("{TOPICS}/{}.wiki", t.id),
            order: t.order,
            nav: t.nav.clone(),
            ..Page::default()
        });
    }

    // ---- the tour's pages (D-210): the hand-written words, then what the repo says
    let facts = tour::Facts::find(root);
    let all_parts = tour::all_parts(&decisions);
    let mut tour_list = Vec::new();
    for spec in &specs {
        let mut s = Sink::default();
        let strict = Strict {
            page: &spec.id,
            directive: &directive,
        };
        let mut html = format!(
            "<div class=\"tour-slot\" data-id=\"{}\"></div>",
            esc(&spec.id)
        );
        html.push_str("<section class=\"commentary\">");
        html.push_str(&md(&spec.body, 0, &ctx, Some(&strict), &mut s));
        html.push_str("</section>");
        let (made, stats) = tour::made(spec, &decisions, &all_parts, root, &facts, &ctx, &mut s);
        html.push_str(&made);
        links.push((spec.id.clone(), std::mem::take(&mut s.links)));
        sink.problems.extend(s.problems);
        tour_list.push(json!({
            "id": spec.id,
            "title": spec.title,
            "kind": spec.kind,
            "model": spec.model,
            "stats": stats,
        }));
        pages.push(Page {
            id: spec.id.clone(),
            title: spec.title.clone(),
            kind: "tour",
            summary: spec.summary.clone(),
            html,
            source: format!("{}/{}.tour", tour::TOUR_DIR, &spec.id[5..]),
            ..Page::default()
        });
    }
    tour::coverage(root, &specs, &mut sink.problems);

    // ---- every link lands somewhere; who links to whom
    let mut cited_by: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (from, to) in &links {
        for id in to {
            if !ctx.titles.contains_key(id) {
                sink.problems
                    .push(format!("{from}: a link to {id}, which is no page"));
            } else if id != from {
                cited_by.entry(id.clone()).or_default().insert(from.clone());
            }
        }
    }
    problems.extend(sink.problems);
    Wiki {
        pages,
        tour: tour_list,
        cited_by,
        problems,
        commit: commit(root),
    }
}

/// The commit the wiki was made from, and whether its sources had changed since.
fn commit(root: &Path) -> String {
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let Some(head) = git(&["log", "-1", "--format=%h %cs"]) else {
        return "unknown".into();
    };
    let dirty = git(&[
        "status",
        "--porcelain",
        "--",
        "decisions.md",
        "docs",
        "bodies",
        "clips",
        "vehicles",
        "policies",
        "demo/wiki",
    ])
    .is_some_and(|s| !s.is_empty());
    if dirty {
        format!("{head}, with changes not yet committed")
    } else {
        head
    }
}

/// The files with this extension in a directory of the repo, sorted by name.
fn files_in(root: &Path, dir: &str, ext: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(root.join(dir))
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(&format!(".{ext}")) && !n.starts_with('.'))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

// ------------------------------------------------------------------ decisions

struct Decision {
    id: String,
    n: u32,
    title: String,
    who: String,
    date: String,
    body: String,
    quote: Option<String>,
}

/// `D-36`, `D-01` or `D-7` as a number.
fn decision_id(s: &str) -> Option<u32> {
    let s = s.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-');
    s.strip_prefix("D-")?.parse().ok()
}

/// Both of the record's heading forms: `### D-01 · Title · who, 2026-10-23` and
/// `## D-31 — Title (2026-11-01)`.
fn parse_decisions(src: &str) -> Vec<Decision> {
    let mut out: Vec<Decision> = Vec::new();
    let mut body = String::new();
    let finish = |out: &mut Vec<Decision>, body: &mut String| {
        if let Some(d) = out.last_mut() {
            d.body = body.trim().to_string();
            d.quote = owner_quote(&d.body);
        }
        body.clear();
    };
    for line in src.lines() {
        let head = line
            .strip_prefix("### D-")
            .or_else(|| line.strip_prefix("## D-"));
        if let Some(rest) = head {
            let (title, who, date);
            let num: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            let after = rest[num.len()..].trim_start();
            if let Some(a) = after.strip_prefix('·') {
                let parts: Vec<&str> = a.split(" · ").map(str::trim).collect();
                let last = parts.last().copied().unwrap_or("");
                if parts.len() > 1 && looks_dated(last) {
                    title = parts[..parts.len() - 1].join(" · ");
                    date = last[last.len() - 10..].to_string();
                    who = last[..last.len() - 10]
                        .trim_end_matches([',', ' '])
                        .to_string();
                } else {
                    (title, who, date) = (parts.join(" · "), String::new(), String::new());
                }
            } else {
                let a = after.trim_start_matches(['—', '-', ' ']);
                match a.rfind('(') {
                    Some(i) if a.ends_with(')') && looks_dated(&a[i + 1..a.len() - 1]) => {
                        title = a[..i].trim().to_string();
                        date = a[i + 1..a.len() - 1].to_string();
                    }
                    _ => (title, date) = (a.to_string(), String::new()),
                }
                who = String::new();
            }
            finish(&mut out, &mut body);
            out.push(Decision {
                id: format!("D-{num}"),
                n: num.parse().unwrap_or(0),
                title,
                who,
                date,
                body: String::new(),
                quote: None,
            });
        } else if !out.is_empty() {
            body.push_str(line);
            body.push('\n');
        }
    }
    finish(&mut out, &mut body);
    out
}

fn looks_dated(s: &str) -> bool {
    let b = s.as_bytes();
    s.len() >= 10 && {
        let d = &b[b.len() - 10..];
        d.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        })
    }
}

/// The owner's first words in a decision: the first quote opened with `: "` in the sentence
/// after "The owner" (or "the owner"); a quote inside it (opened after a space) is part of it.
/// A long one is cut at a word, with an ellipsis.
fn owner_quote(body: &str) -> Option<String> {
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut from = 0;
    while let Some(i) = flat[from..].find("he owner").map(|i| from + i) {
        from = i + 8;
        let ahead = &flat[from..];
        let Some(q) = ahead.find(": \"") else { break };
        // within the sentence and not far
        if ahead[..q].chars().count() > 250 || ahead[..q].contains(". ") {
            continue;
        }
        let open = from + q + 3;
        let mut depth = 1;
        let mut prev = '"';
        let mut end = None;
        for (k, c) in flat[open..].char_indices() {
            if c == '"' {
                if prev == ' ' || prev == '(' {
                    depth += 1;
                } else {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(open + k);
                        break;
                    }
                }
            }
            prev = c;
        }
        let words = flat[open..end?].trim();
        if words.chars().count() < 12 {
            continue;
        }
        if words.chars().count() <= 320 {
            return Some(words.to_string());
        }
        let cut: String = words.chars().take(320).collect();
        let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a);
        return Some(format!("{cut} …"));
    }
    None
}

// ------------------------------------------------------------------ topic pages

struct Topic {
    id: String,
    title: String,
    summary: String,
    nav: String,
    order: Option<i64>,
    body: String,
}

fn parse_topic(file: &str, src: &str, problems: &mut Vec<String>) -> Topic {
    let id = file.trim_end_matches(".wiki").to_string();
    let mut t = Topic {
        id: id.clone(),
        title: id.clone(),
        summary: String::new(),
        nav: String::new(),
        order: None,
        body: String::new(),
    };
    let mut lines = src.lines();
    for line in lines.by_ref() {
        if line.trim().is_empty() {
            break;
        }
        match line.split_once(':') {
            Some(("title", v)) => t.title = v.trim().into(),
            Some(("summary", v)) => t.summary = v.trim().into(),
            Some(("nav", v)) => t.nav = v.trim().into(),
            Some(("order", v)) => t.order = v.trim().parse().ok(),
            _ => problems.push(format!("{TOPICS}/{file}: not a heading line: {line}")),
        }
    }
    t.body = lines.collect::<Vec<_>>().join("\n");
    t
}

// ------------------------------------------------------------------ markdown

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            _ => o.push(c),
        }
    }
    o
}

/// Text for comparing quotes with their sources: no backticks or asterisks, one space between
/// words, straight quotes.
fn norm(s: &str) -> String {
    let s: String = s
        .chars()
        .filter(|c| *c != '`' && *c != '*')
        .map(|c| match c {
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201C}' | '\u{201D}' => '"',
            _ => c,
        })
        .collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A file's words for quoting: as `norm`, with each line's comment marker (`#`, `//`, `///`,
/// `//!`) taken off, so a comment running over lines reads as one sentence.
fn norm_file(s: &str) -> String {
    let lines: Vec<&str> = s
        .lines()
        .map(|l| {
            let t = l.trim_start();
            ["//!", "///", "//", "#"]
                .iter()
                .find_map(|m| t.strip_prefix(m))
                .unwrap_or(t)
        })
        .collect();
    norm(&lines.join(" "))
}

fn first_heading(text: &str, fallback: &str) -> String {
    text.lines()
        .find_map(|l| l.strip_prefix("# "))
        .map(|s| s.trim().replace('`', ""))
        .unwrap_or_else(|| fallback.to_string())
}

fn strip_first_heading(text: &str) -> &str {
    match text.find("\n") {
        Some(i) if text.starts_with("# ") => &text[i + 1..],
        _ => text,
    }
}

/// The first sentence of a markdown text's first paragraph, plain.
fn first_sentence(text: &str) -> String {
    let para: Vec<&str> = text
        .lines()
        .skip_while(|l| l.trim().is_empty() || l.starts_with('#'))
        .take_while(|l| !l.trim().is_empty())
        .collect();
    let flat = norm(&para.join(" "));
    let end = flat.find(". ").map(|i| i + 1).unwrap_or(flat.len());
    flat[..end].chars().take(240).collect()
}

/// A list item's marker: (its indent, ordered, where its words begin).
fn list_marker(line: &str) -> Option<(usize, bool, usize)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let rest = &line[indent..];
    if rest.starts_with("- ") || rest.starts_with("* ") {
        return Some((indent, false, indent + 2));
    }
    let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 && digits < 4 && rest[digits..].starts_with(". ") {
        return Some((indent, true, indent + digits + 2));
    }
    None
}

fn is_separator(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('|') && t.contains('-') && t.chars().all(|c| "|-: ".contains(c))
}

fn is_table_at(lines: &[&str], i: usize) -> bool {
    lines[i].trim_start().starts_with('|') && lines.get(i + 1).is_some_and(|l| is_separator(l))
}

fn is_block_start(lines: &[&str], i: usize) -> bool {
    let t = lines[i].trim_start();
    t.starts_with("```")
        || t.starts_with('#')
        || t.starts_with('>')
        || is_table_at(lines, i)
        || (t.starts_with("{{") && t.trim_end().ends_with("}}"))
}

fn cells(line: &str) -> Vec<String> {
    let t = line.trim().trim_start_matches('|');
    let t = t.strip_suffix('|').unwrap_or(t);
    t.split('|').map(|c| c.trim().to_string()).collect()
}

/// Markdown into HTML: headings (moved down `shift` levels), paragraphs, lists, tables, code,
/// quotes, rules; on a topic page (`strict`) its checks and directives.
fn md(src: &str, shift: usize, ctx: &Ctx, strict: Option<&Strict>, sink: &mut Sink) -> String {
    let lines: Vec<&str> = src.lines().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let t = line.trim();
        if t.is_empty() {
            i += 1;
            continue;
        }
        if t.starts_with("```") {
            let mut code = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with("```") {
                code.push(lines[i]);
                i += 1;
            }
            i += 1;
            out.push_str(&format!(
                "<pre><code>{}</code></pre>",
                esc(&code.join("\n"))
            ));
            continue;
        }
        if t.starts_with("{{") && t.ends_with("}}") {
            let inner = t[2..t.len() - 2].trim();
            match strict {
                Some(s) => match (s.directive)(inner, sink) {
                    Some(h) => out.push_str(&h),
                    None => sink
                        .problems
                        .push(format!("{}: no directive {{{{{inner}}}}}", s.page)),
                },
                None => out.push_str(&format!("<p>{}</p>", esc(t))),
            }
            i += 1;
            continue;
        }
        if t.starts_with('#') {
            let level = t.chars().take_while(|c| *c == '#').count();
            if t[level..].starts_with(' ') {
                let n = (level + shift).clamp(2, 6);
                out.push_str(&format!(
                    "<h{n}>{}</h{n}>",
                    inline(t[level..].trim(), ctx, strict, sink)
                ));
                i += 1;
                continue;
            }
        }
        if is_table_at(&lines, i) {
            let head = cells(lines[i]);
            i += 2;
            out.push_str("<div class=\"tw\"><table><thead><tr>");
            for c in &head {
                out.push_str(&format!("<th>{}</th>", inline(c, ctx, strict, sink)));
            }
            out.push_str("</tr></thead><tbody>");
            while i < lines.len() && lines[i].trim_start().starts_with('|') {
                out.push_str("<tr>");
                for c in cells(lines[i]) {
                    out.push_str(&format!("<td>{}</td>", inline(&c, ctx, strict, sink)));
                }
                out.push_str("</tr>");
                i += 1;
            }
            out.push_str("</tbody></table></div>");
            continue;
        }
        if let Some((i0, ordered, _)) = list_marker(line) {
            // the list runs on through blank lines while what follows belongs to it
            let start = i;
            i += 1;
            while i < lines.len() {
                let l = lines[i];
                if l.trim().is_empty() {
                    let next = (i..lines.len()).find(|&k| !lines[k].trim().is_empty());
                    match next {
                        Some(k)
                            if indent(lines[k]) > i0
                                || list_marker(lines[k]).is_some_and(|m| m.0 == i0) =>
                        {
                            i = k;
                            continue;
                        }
                        _ => break,
                    }
                }
                let belongs = indent(l) > i0
                    || list_marker(l).is_some_and(|m| m.0 >= i0)
                    || (!lines[i - 1].trim().is_empty() && !is_block_start(&lines, i));
                if !belongs {
                    break;
                }
                i += 1;
            }
            out.push_str(&list(
                &lines[start..i],
                i0,
                ordered,
                shift,
                ctx,
                strict,
                sink,
            ));
            continue;
        }
        if t.starts_with('>') {
            let mut q = Vec::new();
            while i < lines.len() && lines[i].trim_start().starts_with('>') {
                let l = lines[i].trim_start();
                q.push(l[1..].strip_prefix(' ').unwrap_or(&l[1..]));
                i += 1;
            }
            out.push_str(&format!(
                "<blockquote>{}</blockquote>",
                md(&q.join("\n"), shift, ctx, strict, sink)
            ));
            continue;
        }
        if t == "---" || t == "***" {
            out.push_str("<hr>");
            i += 1;
            continue;
        }
        let mut para = vec![t];
        i += 1;
        while i < lines.len()
            && !lines[i].trim().is_empty()
            && !is_block_start(&lines, i)
            && list_marker(lines[i]).is_none()
        {
            para.push(lines[i].trim());
            i += 1;
        }
        out.push_str(&format!(
            "<p>{}</p>",
            inline(&para.join(" "), ctx, strict, sink)
        ));
    }
    out
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

#[allow(clippy::too_many_arguments)]
fn list(
    lines: &[&str],
    i0: usize,
    ordered: bool,
    shift: usize,
    ctx: &Ctx,
    strict: Option<&Strict>,
    sink: &mut Sink,
) -> String {
    let mut items: Vec<Vec<String>> = Vec::new();
    let mut width = i0 + 2;
    for l in lines {
        match list_marker(l) {
            Some((ind, _, words)) if ind == i0 => {
                width = words;
                items.push(vec![l[words..].to_string()]);
            }
            _ => {
                let cut = indent(l).min(width);
                if let Some(item) = items.last_mut() {
                    item.push(l[cut.min(l.len())..].to_string());
                }
            }
        }
    }
    let tag = if ordered { "ol" } else { "ul" };
    let mut out = format!("<{tag}>");
    for item in items {
        let html = md(&item.join("\n"), shift, ctx, strict, sink);
        // a one-paragraph item is the paragraph's words
        let tight =
            html.starts_with("<p>") && html.ends_with("</p>") && html.matches("<p>").count() == 1;
        let html = if tight {
            html[3..html.len() - 4].to_string()
        } else {
            html
        };
        out.push_str(&format!("<li>{html}</li>"));
    }
    out + &format!("</{tag}>")
}

fn hold(held: &mut Vec<String>, html: String) -> String {
    held.push(html);
    format!("{HOLD_OPEN}{}{HOLD_CLOSE}", held.len() - 1)
}

fn restore(mut s: String, held: &[String]) -> String {
    while s.contains(HOLD_OPEN) {
        let mut o = String::with_capacity(s.len());
        let mut rest = s.as_str();
        while let Some(a) = rest.find(HOLD_OPEN) {
            o.push_str(&rest[..a]);
            let after = &rest[a + HOLD_OPEN.len_utf8()..];
            let b = after.find(HOLD_CLOSE).unwrap_or(after.len());
            let n: usize = after[..b].parse().unwrap_or(usize::MAX);
            o.push_str(held.get(n).map(String::as_str).unwrap_or(""));
            rest = &after[(b + HOLD_CLOSE.len_utf8()).min(after.len())..];
        }
        o.push_str(rest);
        s = o;
    }
    s
}

/// A line's words into HTML: code, links, emphasis, decisions linked; on a topic page its
/// quotes checked against their sources and its numbers against its quotes.
fn inline(s: &str, ctx: &Ctx, strict: Option<&Strict>, sink: &mut Sink) -> String {
    let mut held = Vec::new();
    // 1. code spans, set aside whole
    let mut t = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('`') {
        let run = rest[i..].chars().take_while(|&c| c == '`').count();
        let after = &rest[i + run..];
        match after.find(&"`".repeat(run)) {
            Some(j) => {
                t.push_str(&rest[..i]);
                let code = after[..j].trim();
                let html = match ctx.paths.get(code) {
                    Some(id) => {
                        sink.links.insert(id.clone());
                        format!(
                            "<a class=\"src\" href=\"#/{id}\"><code>{}</code></a>",
                            esc(code)
                        )
                    }
                    None => format!("<code>{}</code>", esc(code)),
                };
                t.push_str(&hold(&mut held, html));
                rest = &after[j + run..];
            }
            None => {
                t.push_str(&rest[..i + run]);
                rest = after;
            }
        }
    }
    t.push_str(rest);
    // 2. a topic page's quotes, citations and links; then its numbers
    if let Some(st) = strict {
        t = checked(&t, ctx, st.page, sink, &mut held);
        numbers(&t, st.page, sink);
    }
    // 3. links [words](where)
    t = md_links(&t, ctx, sink, &mut held);
    // 4. the rest
    let h = emphasis(&esc(&t));
    let h = decision_refs(&h, ctx, sink);
    restore(h, &held)
}

/// A topic page's `"quote" [SOURCE]`, `[D-n]`, bare D-n and `[[page]]`, checked and set aside.
fn checked(t: &str, ctx: &Ctx, page: &str, sink: &mut Sink, held: &mut Vec<String>) -> String {
    let mut o = String::new();
    let mut rest = t;
    loop {
        let next = [
            rest.find('"'),
            rest.find("[["),
            rest.find("D-"),
            rest.find("[file:"),
        ]
        .into_iter()
        .flatten()
        .min();
        let Some(i) = next else { break };
        o.push_str(&rest[..i]);
        let at = &rest[i..];
        if let Some(inner) = at.strip_prefix("[file:") {
            // a file named as a source, with no quote
            let Some(end) = inner.find(']') else {
                sink.problems.push(format!("{page}: [file: with no ]"));
                o.push_str("[file:");
                rest = inner;
                continue;
            };
            let path = inner[..end].trim();
            let safe = !path.contains("..") && !path.starts_with('/');
            if !safe || !ctx.root.join(path).is_file() {
                sink.problems.push(format!("{page}: no file {path}"));
            }
            let chip = match ctx.paths.get(path) {
                Some(id) => {
                    sink.links.insert(id.clone());
                    format!("<a class=\"f\" href=\"#/{id}\">{}</a>", esc(path))
                }
                None => format!("<span class=\"f\">{}</span>", esc(path)),
            };
            o.push_str(&hold(held, chip));
            rest = &inner[end + 1..];
        } else if let Some(inner) = at.strip_prefix("[[") {
            let Some(end) = inner.find("]]") else {
                sink.problems.push(format!("{page}: [[ with no ]]"));
                o.push_str("[[");
                rest = inner;
                continue;
            };
            let (id, words) = match inner[..end].split_once('|') {
                Some((a, b)) => (a.trim(), Some(b.trim())),
                None => (inner[..end].trim(), None),
            };
            let title = ctx.titles.get(id).cloned();
            if title.is_none() {
                sink.problems.push(format!("{page}: [[{id}]] is no page"));
            }
            sink.links.insert(id.to_string());
            let words = words
                .map(str::to_string)
                .or(title)
                .unwrap_or_else(|| id.into());
            o.push_str(&hold(
                held,
                format!("<a href=\"#/{}\">{}</a>", esc(id), emphasis(&esc(&words))),
            ));
            rest = &inner[end + 2..];
        } else if let Some(inner) = at.strip_prefix('"') {
            let Some(end) = inner.find('"') else {
                sink.problems
                    .push(format!("{page}: a quote that never closes"));
                o.push('"');
                rest = inner;
                continue;
            };
            let words = &inner[..end];
            let after = &inner[end + 1..];
            let gap = after.len() - after.trim_start().len();
            let cite = after.trim_start().strip_prefix('[').and_then(|a| {
                let close = a.find(']')?;
                Some((&a[..close], gap + close + 2))
            });
            let Some((source, used)) = cite else {
                sink.problems.push(format!(
                    "{page}: a quote with no source: \"{}\"",
                    short(words)
                ));
                o.push_str(&hold(held, format!("<q>{}</q>", esc(words))));
                rest = after;
                continue;
            };
            if words.contains(HOLD_OPEN) {
                sink.problems
                    .push(format!("{page}: code inside a quote: \"{}\"", short(words)));
            }
            let (found, chip) = quote_source(words, source, ctx, sink);
            if !found {
                sink.problems
                    .push(format!("{page}: not in {source}: \"{}\"", short(words)));
            }
            let class = if found { "v" } else { "v broken" };
            o.push_str(&hold(
                held,
                format!("<q class=\"{class}\">{}</q>{chip}", esc(words)),
            ));
            rest = &after[used..];
        } else {
            // D-n: a citation, bare or in brackets
            let bracketed = o.ends_with('[');
            let before = o.trim_end_matches('[').chars().next_back();
            let num: String = at[2..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if num.is_empty() || before.is_some_and(|c| c.is_alphanumeric()) {
                o.push_str("D-");
                rest = &at[2..];
                continue;
            }
            let n: u32 = num.parse().unwrap_or(0);
            let mut used = 2 + num.len();
            let chip = match ctx.decisions.get(&n) {
                Some((id, _)) => {
                    sink.links.insert(id.clone());
                    format!("<a class=\"d\" href=\"#/{id}\">{id}</a>")
                }
                None => {
                    sink.problems.push(format!("{page}: no decision D-{num}"));
                    format!("<span class=\"d broken\">D-{num}</span>")
                }
            };
            if bracketed && at[used..].starts_with(']') {
                o.pop();
                used += 1;
            }
            o.push_str(&hold(held, chip));
            rest = &at[used..];
        }
    }
    o.push_str(rest);
    o
}

fn short(s: &str) -> String {
    let s: String = s.chars().take(70).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether a quote stands in its source (a decision, or `file:PATH`), and the source's chip.
fn quote_source(words: &str, source: &str, ctx: &Ctx, sink: &mut Sink) -> (bool, String) {
    let text = if let Some(path) = source.strip_prefix("file:") {
        let path = path.trim();
        let safe = !path.contains("..") && !path.starts_with('/');
        let mut files = ctx.files.borrow_mut();
        let text = files
            .entry(path.to_string())
            .or_insert_with(|| {
                safe.then(|| {
                    std::fs::read_to_string(ctx.root.join(path))
                        .ok()
                        .map(|s| norm_file(&s))
                })
                .flatten()
            })
            .clone();
        let chip = match ctx.paths.get(path) {
            Some(id) => {
                sink.links.insert(id.clone());
                format!("<a class=\"f\" href=\"#/{id}\">{}</a>", esc(path))
            }
            None => format!("<span class=\"f\">{}</span>", esc(path)),
        };
        (text, chip)
    } else {
        match decision_id(source).and_then(|n| ctx.decisions.get(&n)) {
            Some((id, text)) => {
                sink.links.insert(id.clone());
                (
                    Some(text.clone()),
                    format!("<a class=\"d\" href=\"#/{id}\">{id}</a>"),
                )
            }
            None => (
                None,
                format!("<span class=\"d broken\">{}</span>", esc(source)),
            ),
        }
    };
    let (text, chip) = text;
    let Some(text) = text else {
        return (false, chip);
    };
    // the pieces either side of an ellipsis, each in the source, in order
    let mut from = 0;
    for piece in norm(words)
        .split('…')
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        match text[from..].find(piece) {
            Some(i) => from += i + piece.len(),
            None => return (false, chip),
        }
    }
    (true, chip)
}

/// A topic page's numbers outside its quotes and code: each a problem.
fn numbers(t: &str, page: &str, sink: &mut Sink) {
    let mut word = String::new();
    let mut held = false;
    let mut flush = |word: &mut String, at: usize| {
        // a word with a digit and no letter (BSD-3 and 4x4 are names; 12 and 10-20 are numbers)
        if word.chars().any(|c| c.is_ascii_digit()) && !word.chars().any(char::is_alphabetic) {
            let a = t[..at].char_indices().rev().nth(30).map_or(0, |(i, _)| i);
            let mut ctx = String::new();
            let mut inside = false;
            for c in t[a..].chars().take(60) {
                match c {
                    HOLD_OPEN => inside = true,
                    HOLD_CLOSE => {
                        inside = false;
                        ctx.push('…');
                    }
                    _ if !inside => ctx.push(c),
                    _ => {}
                }
            }
            sink.problems.push(format!(
                "{page}: a number outside a quote: {word} (…{}…)",
                ctx.trim()
            ));
        }
        word.clear();
    };
    let chars: Vec<(usize, char)> = t.char_indices().collect();
    for (k, &(i, c)) in chars.iter().enumerate() {
        let joins = c == '-'
            && k > 0
            && chars[k - 1].1.is_alphanumeric()
            && chars.get(k + 1).is_some_and(|n| n.1.is_alphanumeric());
        if c == HOLD_OPEN {
            held = true;
            flush(&mut word, i);
        } else if c == HOLD_CLOSE {
            held = false;
        } else if held {
        } else if c.is_alphanumeric() || c == '_' || joins {
            word.push(c);
        } else {
            flush(&mut word, i);
        }
    }
    flush(&mut word, t.len());
}

/// `[words](where)`: a page of the wiki, a repo path with a page, or the web.
fn md_links(t: &str, ctx: &Ctx, sink: &mut Sink, held: &mut Vec<String>) -> String {
    let mut o = String::new();
    let mut rest = t;
    while let Some(i) = rest.find('[') {
        let at = &rest[i..];
        let parsed = at.find("](").and_then(|m| {
            let close = at[m + 2..].find(')')?;
            let words = &at[1..m];
            let to = &at[m + 2..m + 2 + close];
            (!words.contains('[') && !to.contains(' ')).then_some((words, to, m + 3 + close))
        });
        let Some((words, to, used)) = parsed else {
            o.push_str(&rest[..i + 1]);
            rest = &rest[i + 1..];
            continue;
        };
        o.push_str(&rest[..i]);
        let words_html = emphasis(&esc(words));
        let html = if let Some(id) = to.strip_prefix("#/") {
            sink.links.insert(id.to_string());
            format!("<a href=\"#/{}\">{words_html}</a>", esc(id))
        } else if to.starts_with("http://") || to.starts_with("https://") {
            format!(
                "<a href=\"{}\" rel=\"noopener\" target=\"_blank\">{words_html}</a>",
                esc(to)
            )
        } else if let Some(id) = ctx.paths.get(to) {
            sink.links.insert(id.clone());
            format!("<a href=\"#/{}\">{words_html}</a>", esc(id))
        } else {
            words_html
        };
        o.push_str(&hold(held, html));
        rest = &at[used..];
    }
    o.push_str(rest);
    o
}

/// `**strong**` and `*emphasis*`, in text already escaped.
fn emphasis(h: &str) -> String {
    let parts: Vec<&str> = h.split("**").collect();
    let mut o = String::new();
    let pairs = (parts.len() - 1) / 2 * 2;
    for (k, p) in parts.iter().enumerate() {
        if k > 0 {
            if k <= pairs {
                o.push_str(if k % 2 == 1 { "<strong>" } else { "</strong>" });
            } else {
                o.push_str("**");
            }
        }
        o.push_str(p);
    }
    // single stars round words: *these words*
    let chars: Vec<char> = o.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let opens = c == '*'
            && chars
                .get(i + 1)
                .is_some_and(|n| !n.is_whitespace() && *n != '*')
            && (i == 0 || !chars[i - 1].is_alphanumeric());
        if opens {
            let close = (i + 2..chars.len()).find(|&j| {
                chars[j] == '*'
                    && !chars[j - 1].is_whitespace()
                    && chars.get(j + 1).is_none_or(|n| !n.is_alphanumeric())
            });
            if let Some(j) = close {
                out.push_str("<em>");
                out.extend(&chars[i + 1..j]);
                out.push_str("</em>");
                i = j + 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// D-n in a source's words linked to its decision, unless it is gmgof's ("gmgof D-209", "its
/// D-92") or no decision of this record.
fn decision_refs(h: &str, ctx: &Ctx, sink: &mut Sink) -> String {
    let mut o = String::new();
    let mut rest = h;
    while let Some(i) = rest.find("D-") {
        let before = &rest[..i];
        o.push_str(before);
        let num: String = rest[i + 2..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        let prior = format!("{o}");
        let theirs = ["gmgof ", "gmgof's ", "its ", "gmgof&#39;s "]
            .iter()
            .any(|p| prior.ends_with(p));
        let joined = prior
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric());
        let n: Option<u32> = num.parse().ok();
        match n.and_then(|n| ctx.decisions.get(&n)) {
            Some((id, _)) if !theirs && !joined => {
                sink.links.insert(id.clone());
                o.push_str(&format!("<a class=\"d\" href=\"#/{id}\">D-{num}</a>"));
            }
            _ => o.push_str(&format!("D-{num}")),
        }
        rest = &rest[i + 2 + num.len()..];
    }
    o.push_str(rest);
    o
}

// ------------------------------------------------------------------ the timeline

fn timeline_html(decisions: &[Decision]) -> String {
    let mut h = String::from(
        "<div class=\"timeline\"><div class=\"tl-bar\"><input class=\"tl-filter\" type=\"search\" placeholder=\"filter the decisions\" aria-label=\"filter the decisions\"><button type=\"button\" class=\"tl-order\">newest first</button><span class=\"tl-count\"></span></div><ol class=\"tl\">",
    );
    for d in decisions {
        h.push_str(&format!(
            "<li data-id=\"{id}\"><div class=\"tl-head\"><a class=\"d\" href=\"#/{id}\">{id}</a><span class=\"tl-date\">{}</span>{}</div><a class=\"tl-t\" href=\"#/{id}\">{}</a>",
            esc(&d.date),
            if d.who.is_empty() {
                String::new()
            } else {
                format!("<span class=\"tl-who\">{}</span>", esc(&d.who))
            },
            esc(&d.title),
            id = d.id,
        ));
        if let Some(q) = &d.quote {
            h.push_str(&format!("<q class=\"tl-q\">{}</q>", esc(q)));
        }
        h.push_str("</li>");
    }
    h + "</ol></div>"
}

// ------------------------------------------------------------------ vehicles

/// A vehicle file read as text, kept as written: each key's value and comment in its
/// section, the comment lines before them, the panels in order.
#[derive(Default)]
struct Toml {
    /// The comment lines before the first key.
    head: Vec<String>,
    /// (section, key, value as written, the line's comment, the comment lines above it)
    keys: Vec<(String, String, String, String, Vec<String>)>,
    /// The panels' keys, in order.
    panels: Vec<Vec<(String, String)>>,
    /// Every `[[section]]` entry's keys, in order, with its section (a thing's parts, joints
    /// and behaviours).
    entries: Vec<(String, Vec<(String, String)>)>,
}

impl Toml {
    fn parse(src: &str) -> Toml {
        let mut t = Toml::default();
        let mut section = String::new();
        let mut notes: Vec<String> = Vec::new();
        let mut started = false;
        let lines: Vec<&str> = src.lines().collect();
        let mut i = 0;
        while i < lines.len() {
            let line = lines[i].trim();
            i += 1;
            if let Some(c) = line.strip_prefix('#') {
                let c = c.strip_prefix(' ').unwrap_or(c).to_string();
                if started {
                    notes.push(c)
                } else {
                    t.head.push(c)
                }
                continue;
            }
            if line.is_empty() {
                if !started && !t.head.is_empty() {
                    started = true;
                }
                continue;
            }
            started = true;
            if line.starts_with("[[") {
                section = line.trim_matches(['[', ']']).to_string();
                t.panels.push(Vec::new());
                t.entries.push((section.clone(), Vec::new()));
                notes.clear();
                continue;
            }
            if line.starts_with('[') {
                section = line.trim_matches(['[', ']']).to_string();
                notes.clear();
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let mut value = v.trim().to_string();
            // a value over several lines: a long string, or an array left open
            if value.starts_with("\"\"\"") {
                while !(value.len() > 3 && value.ends_with("\"\"\"")) && i < lines.len() {
                    value.push('\n');
                    value.push_str(lines[i]);
                    i += 1;
                }
            } else {
                while value.matches('[').count() > value.matches(']').count() && i < lines.len() {
                    value.push(' ');
                    value.push_str(lines[i].split(" #").next().unwrap_or("").trim());
                    i += 1;
                }
            }
            let (value, comment) = split_comment(&value);
            let key = k.trim().to_string();
            if t.panels.last().is_some() && section == "panel" {
                t.panels
                    .last_mut()
                    .unwrap()
                    .push((key.clone(), value.clone()));
            }
            if let Some((sec, keys)) = t.entries.last_mut() {
                if *sec == section {
                    keys.push((key.clone(), value.clone()));
                }
            }
            t.keys.push((
                section.clone(),
                key,
                value,
                comment,
                std::mem::take(&mut notes),
            ));
        }
        t
    }

    fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.keys
            .iter()
            .find(|k| k.0 == section && k.1 == key)
            .map(|k| k.2.as_str())
    }
}

/// A value and the comment after it (a `#` outside quotes).
fn split_comment(v: &str) -> (String, String) {
    if v.starts_with("\"\"\"") {
        return (v.to_string(), String::new());
    }
    let mut quoted = false;
    for (i, c) in v.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '#' if !quoted => {
                return (v[..i].trim().to_string(), v[i + 1..].trim().to_string());
            }
            _ => {}
        }
    }
    (v.trim().to_string(), String::new())
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    let v = v
        .strip_prefix("\"\"\"")
        .and_then(|s| s.strip_suffix("\"\"\""))
        .or_else(|| v.strip_prefix('"').and_then(|s| s.strip_suffix('"')))
        .unwrap_or(v);
    v.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn vehicle_title(stem: &str, t: &Toml) -> String {
    t.get("", "name")
        .map(unquote)
        .unwrap_or_else(|| stem.to_string())
}

fn vehicle_page(t: &Toml, ctx: &Ctx, sink: &mut Sink) -> String {
    let mut h = String::new();
    if let Some(about) = t.get("", "about") {
        h.push_str(&format!(
            "<p class=\"lede\">{}</p>",
            inline(&unquote(about), ctx, None, sink)
        ));
    }
    h.push_str(&md(&t.head.join("\n"), 1, ctx, None, sink));
    let mut sections: Vec<&str> = Vec::new();
    for k in &t.keys {
        if k.0 != "panel" && !sections.contains(&k.0.as_str()) {
            sections.push(&k.0);
        }
    }
    h.push_str("<h2>Its numbers, as the file has them</h2>");
    for s in sections {
        let label = if s.is_empty() { "the file" } else { s };
        h.push_str(&format!(
            "<h3><code>[{}]</code></h3><div class=\"tw\"><table class=\"kv\"><tbody>",
            esc(label)
        ));
        for (_, key, value, comment, notes) in t.keys.iter().filter(|k| k.0 == s) {
            if key == "about" {
                continue;
            }
            let mut note = notes.join(" ");
            if !comment.is_empty() {
                if !note.is_empty() {
                    note.push(' ');
                }
                note.push_str(comment);
            }
            h.push_str(&format!(
                "<tr><th><code>{}</code></th><td><code>{}</code></td><td>{}</td></tr>",
                esc(key),
                esc(&unquote_short(value)),
                inline(&note, ctx, None, sink)
            ));
        }
        h.push_str("</tbody></table></div>");
    }
    if !t.panels.is_empty() {
        h.push_str(&format!(
            "<h2>Its pieces</h2><p>{} panels: what each weighs, what tears it off, and how it hangs. The rules are in <a href=\"#/vehicles/README.md\"><code>vehicles/README.md</code></a>.</p>",
            t.panels.len()
        ));
        sink.links.insert("vehicles/README.md".into());
        h.push_str("<div class=\"tw\"><table><thead><tr><th>panel</th><th>kg</th><th>breaks (N)</th><th>held by</th></tr></thead><tbody>");
        for p in &t.panels {
            let get = |k: &str| p.iter().find(|(a, _)| a == k).map(|(_, v)| unquote(v));
            let held: Vec<String> = ["hinge", "crush", "pin", "bend", "sprung", "on", "air"]
                .iter()
                .filter_map(|k| get(k).map(|v| format!("{k} {v}")))
                .collect();
            h.push_str(&format!(
                "<tr><td><code>{}</code></td><td>{}</td><td>{}</td><td><small>{}</small></td></tr>",
                esc(&get("id").unwrap_or_default()),
                esc(&get("mass").unwrap_or_default()),
                esc(&get("breaks").unwrap_or_default()),
                esc(&if held.is_empty() {
                    "a weld".to_string()
                } else {
                    held.join("; ")
                })
            ));
        }
        h.push_str("</tbody></table></div>");
    }
    h
}

/// A thing's page (D-127): its file's words, its numbers, then its parts, its joints and its
/// behaviours as tables.
fn thing_page(t: &Toml, ctx: &Ctx, sink: &mut Sink) -> String {
    let mut h = String::new();
    if let Some(about) = t.get("", "about") {
        h.push_str(&format!(
            "<p class=\"lede\">{}</p>",
            inline(&unquote(about), ctx, None, sink)
        ));
    }
    h.push_str(&md(&t.head.join("\n"), 1, ctx, None, sink));
    h.push_str("<h2>Its numbers, as the file has them</h2>");
    for s in ["", "dimensions"] {
        let keys: Vec<_> = t
            .keys
            .iter()
            .filter(|k| k.0 == s && k.1 != "about")
            .collect();
        if keys.is_empty() {
            continue;
        }
        let label = if s.is_empty() { "the file" } else { s };
        h.push_str(&format!(
            "<h3><code>[{}]</code></h3><div class=\"tw\"><table class=\"kv\"><tbody>",
            esc(label)
        ));
        for (_, key, value, comment, notes) in keys {
            let mut note = notes.join(" ");
            if !comment.is_empty() {
                if !note.is_empty() {
                    note.push(' ');
                }
                note.push_str(comment);
            }
            h.push_str(&format!(
                "<tr><th><code>{}</code></th><td><code>{}</code></td><td>{}</td></tr>",
                esc(key),
                esc(&unquote_short(value)),
                inline(&note, ctx, None, sink)
            ));
        }
        h.push_str("</tbody></table></div>");
    }
    let get = |e: &[(String, String)], k: &str| -> String {
        e.iter()
            .find(|(a, _)| a == k)
            .map(|(_, v)| unquote(v))
            .unwrap_or_default()
    };
    let parts: Vec<_> = t.entries.iter().filter(|e| e.0 == "part").collect();
    if !parts.is_empty() {
        h.push_str(&format!(
            "<h2>Its parts</h2><p>{} part{}: a shape, its size (full extents, metres), where it sits and its colour. The rules are in <a href=\"#/things/README.md\"><code>things/README.md</code></a>.</p>",
            parts.len(),
            if parts.len() == 1 { "" } else { "s" }
        ));
        sink.links.insert("things/README.md".into());
        h.push_str("<div class=\"tw\"><table><thead><tr><th>part</th><th>shape</th><th>size</th><th>at</th><th>turned</th><th>colour</th></tr></thead><tbody>");
        for (_, e) in &parts {
            let shape = get(e, "shape");
            let mut at = get(e, "at");
            let off = get(e, "offset");
            if !off.is_empty() {
                at = format!("{at} + {off} along itself");
            }
            h.push_str(&format!(
                "<tr><td><code>{}</code></td><td>{}</td><td><code>{}</code></td><td><code>{}</code></td><td><code>{}</code></td><td><code>{}</code></td></tr>",
                esc(&get(e, "id")),
                esc(if shape.is_empty() { "box" } else { &shape }),
                esc(&get(e, "size")),
                esc(&at),
                esc(&get(e, "turn")),
                esc(&get(e, "colour"))
            ));
        }
        h.push_str("</tbody></table></div>");
    }
    let joints: Vec<_> = t.entries.iter().filter(|e| e.0 == "joint").collect();
    h.push_str("<h2>What holds it</h2>");
    if joints.is_empty() {
        h.push_str("<p>Nothing: it is free.</p>");
    } else {
        h.push_str("<div class=\"tw\"><table><thead><tr><th>joint</th><th>part</th><th>to</th><th>at</th><th>breaks (N)</th><th>twist (N·m)</th></tr></thead><tbody>");
        for (_, e) in &joints {
            let kind = get(e, "kind");
            let to = get(e, "to");
            h.push_str(&format!(
                "<tr><td>{}</td><td><code>{}</code></td><td><code>{}</code></td><td><code>{}</code></td><td>{}</td><td>{}</td></tr>",
                esc(if kind.is_empty() { "weld" } else { &kind }),
                esc(&get(e, "part")),
                esc(if to.is_empty() { "world" } else { &to }),
                esc(&get(e, "at")),
                esc(&get(e, "breaks")),
                esc(&get(e, "twist"))
            ));
        }
        h.push_str("</tbody></table></div>");
    }
    let behaviours: Vec<_> = t.entries.iter().filter(|e| e.0 == "behaviour").collect();
    if !behaviours.is_empty() {
        h.push_str("<h2>What it does</h2><div class=\"tw\"><table><thead><tr><th>behaviour</th><th>its numbers</th></tr></thead><tbody>");
        for (_, e) in &behaviours {
            let nums: Vec<String> = e
                .iter()
                .filter(|(k, _)| k != "kind")
                .map(|(k, v)| format!("{k} {}", unquote(v)))
                .collect();
            h.push_str(&format!(
                "<tr><td><code>{}</code></td><td>{}</td></tr>",
                esc(&get(e, "kind")),
                esc(&nums.join("; "))
            ));
        }
        h.push_str("</tbody></table></div>");
    }
    h
}

fn unquote_short(v: &str) -> String {
    let u = unquote(v);
    if u.chars().count() > 90 {
        u.chars().take(88).collect::<String>() + " …"
    } else {
        u
    }
}

// ------------------------------------------------------------------ bodies

/// Every row of every table in a markdown file, keyed by its first cell (backticks off):
/// the table's headings with the row's cells.
fn table_rows(text: &str) -> BTreeMap<String, Vec<(String, String)>> {
    let lines: Vec<&str> = text.lines().collect();
    let mut rows = BTreeMap::new();
    let mut i = 0;
    while i < lines.len() {
        if is_table_at(&lines, i) {
            let head = cells(lines[i]);
            i += 2;
            while i < lines.len() && lines[i].trim_start().starts_with('|') {
                let row = cells(lines[i]);
                let key = row
                    .first()
                    .map(|c| c.trim_matches('`').to_string())
                    .unwrap_or_default();
                rows.entry(key)
                    .or_insert_with(|| head.iter().cloned().zip(row).collect());
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    rows
}

fn body_page(
    name: &str,
    rows: &BTreeMap<String, Vec<(String, String)>>,
    manifest: &Value,
    ctx: &Ctx,
    sink: &mut Sink,
) -> (String, String) {
    let root = &ctx.root;
    let mut h = String::new();
    let mut summary = String::new();
    let file = root.join(format!("bodies/{name}.gmbd"));
    sink.links.insert("bodies/README.md".into());
    match std::fs::read_to_string(&file) {
        Ok(text) => {
            let first = text.lines().next().unwrap_or("");
            let w: Vec<&str> = first.split_whitespace().collect();
            h.push_str("<h2>The body</h2>");
            if w.first() == Some(&"gmbd-cut") {
                let base = w.get(3).copied().unwrap_or("").trim_end_matches(".gmbd");
                let cut: Vec<&str> = w.iter().skip(5).copied().collect();
                summary = format!("{base} with {} cut off", cut.join(", "));
                h.push_str(&format!(
                    "<p>A cut body: <a href=\"#/body/{base}\">{base}</a> without its {}. The cut parts stay in its skeleton as sensors, with a hundredth of their mass and muscle; they touch nothing and are not drawn (<a href=\"#/bodies/README.md\"><code>bodies/README.md</code></a>).</p>",
                    esc(&cut.join(", "))
                ));
                sink.links.insert(format!("body/{base}"));
            } else {
                let field = |k: &str| {
                    w.iter()
                        .position(|x| *x == k)
                        .and_then(|i| w.get(i + 1))
                        .copied()
                        .unwrap_or("?")
                };
                let parts = text.lines().filter(|l| l.starts_with("part ")).count();
                let faces: usize = text
                    .lines()
                    .filter(|l| l.starts_with("part "))
                    .filter_map(|l| {
                        let p: Vec<&str> = l.split_whitespace().collect();
                        p.iter()
                            .position(|x| *x == "faces")
                            .and_then(|i| p.get(i + 1)?.parse::<usize>().ok())
                    })
                    .sum();
                h.push_str(&format!(
                    "<p>Its file, <code>bodies/{name}.gmbd</code>: {parts} rigid parts, {} kg, the pelvis {} m up standing, {faces} faces drawn.</p>",
                    esc(field("mass")),
                    esc(field("pelvis_height"))
                ));
            }
            if let Some(row) = rows.get(name) {
                h.push_str("<dl class=\"row\">");
                for (k, v) in row.iter().skip(1) {
                    h.push_str(&format!(
                        "<dt>{}</dt><dd>{}</dd>",
                        esc(k),
                        inline(v, ctx, None, sink)
                    ));
                }
                h.push_str("</dl>");
                if summary.is_empty() {
                    let get = |k: &str| row.iter().find(|(a, _)| a == k).map(|(_, v)| norm(v));
                    summary = [get("model"), get("author, licence")]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" · ");
                }
            }
        }
        Err(_) => {
            summary = "no body file: its body is built into the lab".into();
            h.push_str(&format!(
                "<p>No body file: {name}'s body is built into the lab (<code>crates/lab</code>); its policies are in <code>policies/{name}/</code>.</p>"
            ));
        }
    }
    // its brain
    let dir = root.join(format!("policies/{name}"));
    let brain = std::fs::read_to_string(dir.join("brain.toml")).ok();
    let mut used = BTreeSet::new();
    if let Some(b) = &brain {
        let mut skills = String::new();
        let mut notes: Vec<Vec<&str>> = Vec::new();
        let mut fresh = true;
        for line in b.lines() {
            let l = line.trim();
            if let Some(c) = l.strip_prefix('#') {
                let c = c.trim();
                // a skill's note ("getup: ...", "walk-12_01-kerb: ...") or a later round
                // ("Then ...", "(2026-11-01, ...") starts a paragraph of its own
                let head: String = c
                    .chars()
                    .take_while(|ch| {
                        ch.is_ascii_lowercase() || ch.is_ascii_digit() || "_-".contains(*ch)
                    })
                    .collect();
                let starts = fresh
                    || (!head.is_empty() && c[head.len()..].starts_with([':', ',']))
                    || c.starts_with("Then ")
                    || c.starts_with("(20");
                if starts {
                    notes.push(Vec::new());
                }
                fresh = false;
                if let Some(n) = notes.last_mut() {
                    n.push(c);
                }
            } else if let Some((k, v)) = l.split_once('=') {
                fresh = true;
                let names: Vec<String> = v
                    .trim()
                    .trim_matches(['[', ']'])
                    .split(',')
                    .map(|s| s.trim().trim_matches('"').to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                used.extend(names.iter().cloned());
                skills.push_str(&format!(
                    "<tr><th><b>{}</b></th><td>{}</td></tr>",
                    esc(k.trim()),
                    names
                        .iter()
                        .map(|n| format!("<code>{}</code>", esc(n)))
                        .collect::<Vec<_>>()
                        .join(" ")
                ));
            }
        }
        h.push_str(&format!(
            "<h2>Its brain</h2><p>The skills its brain switches between (<code>policies/{name}/brain.toml</code>, read by <code>crates/gmat/src/brain.rs</code>), each a trained policy:</p><div class=\"tw\"><table class=\"kv skills\"><tbody>{skills}</tbody></table></div><h3>What its file says each passed</h3><div class=\"brain\">"
        ));
        for n in notes {
            h.push_str(&format!("<p>{}</p>", inline(&n.join(" "), ctx, None, sink)));
        }
        h.push_str("</div>");
    }
    // its policies
    let mut policies: Vec<String> = std::fs::read_dir(&dir)
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".gmpl"))
                .map(|n| n.trim_end_matches(".gmpl").to_string())
                .collect()
        })
        .unwrap_or_default();
    policies.sort();
    if !policies.is_empty() {
        h.push_str(&format!(
            "<h2>Its policies</h2><p>The trained walkers and skills in <code>policies/{name}/</code> ({} files){}:</p><ul class=\"pol\">",
            policies.len(),
            if brain.is_some() { "; those its brain uses are marked" } else { "" }
        ));
        for p in &policies {
            let mark = if used.contains(p) {
                " <span class=\"tag\">in its brain</span>"
            } else {
                ""
            };
            h.push_str(&format!("<li><code>{}</code>{mark}</li>", esc(p)));
        }
        h.push_str("</ul>");
    }
    // its replays
    let scenes: Vec<&Value> = manifest["scenes"]
        .as_array()
        .map(|s| {
            s.iter()
                .filter(|s| {
                    let b = s["body"].as_str().unwrap_or("");
                    b == name || b == format!("bodies/{name}.gmbd")
                })
                .collect()
        })
        .unwrap_or_default();
    if !scenes.is_empty() {
        h.push_str("<h2>Replays</h2><p>Recorded runs with this body, each captioned from its own measurements by the recorder:</p><ul class=\"scenes\">");
        for s in scenes {
            let id = s["id"].as_str().unwrap_or("");
            h.push_str(&format!(
                "<li><a href=\"#/replays/{}\">{}</a><small>{}</small></li>",
                esc(id),
                esc(s["title"].as_str().unwrap_or(id)),
                esc(s["blurb"].as_str().unwrap_or(""))
            ));
        }
        h.push_str("</ul>");
    }
    (h, summary)
}

// ------------------------------------------------------------------ the game's help

/// The game page's own help line on foot and its tools' names, as the page shows them.
fn game_help(page: &str) -> Result<String, String> {
    // the help, in its popup over the game's pause screen (D-103, D-120): a JSON block beside it,
    // columns of parts, each a title and its rows, a row [keys, what they do] (no keys: a note)
    const OPEN: &str = "<script type=\"application/json\" id=\"help-keys\">";
    let json = page
        .find(OPEN)
        .map(|i| &page[i + OPEN.len()..])
        .and_then(|s| s.find("</script>").map(|j| &s[..j]))
        .ok_or("the help (<script type=\"application/json\" id=\"help-keys\">) is not found")?;
    let cols: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("the help is not JSON: {e}"))?;
    let bad = || "the help is not columns of {title, rows: [[keys, what]]}".to_string();
    let mut h = String::from(
        "<div class=\"help\"><p class=\"cap\">The help, behind the Help button on the game's pause screen (Esc, or H in the game):</p>",
    );
    for col in cols.as_array().ok_or_else(bad)? {
        for part in col.as_array().ok_or_else(bad)? {
            let title = part["title"].as_str().ok_or_else(bad)?;
            h.push_str(&format!("<p class=\"cap\"><b>{}</b></p><ul>", esc(title)));
            for row in part["rows"].as_array().ok_or_else(bad)? {
                let (keys, what) = match row.as_array().map(|r| r.as_slice()) {
                    Some([k, w]) => (k.as_str().ok_or_else(bad)?, w.as_str().ok_or_else(bad)?),
                    _ => return Err(bad()),
                };
                if keys.is_empty() {
                    h.push_str(&format!("<li>{}</li>", esc(what)));
                } else {
                    h.push_str(&format!("<li><b>{}</b> {}</li>", esc(keys), esc(what)));
                }
            }
            h.push_str("</ul>");
        }
    }
    h.push_str("</div>");
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_pages_help_reads() {
        let h = game_help(include_str!("../../../play/web/index.html")).expect("the help");
        let parts = h.matches("<ul>").count();
        let rows = h.matches("<li>").count();
        println!("the game page's help: {parts} parts, {rows} rows");
        for title in ["On foot", "The gravity wand", "Driving", "Riding shotgun"] {
            assert!(h.contains(title), "no {title} in the help");
        }
        assert!(parts >= 8 && rows >= 40, "{parts} parts, {rows} rows");
        assert!(game_help("<p>no help here</p>").is_err());
    }

    fn ctx() -> Ctx {
        let mut c = Ctx {
            root: PathBuf::from("."),
            decisions: BTreeMap::new(),
            titles: BTreeMap::new(),
            paths: BTreeMap::new(),
            files: RefCell::new(HashMap::new()),
        };
        c.decisions.insert(
            9,
            (
                "D-09".into(),
                norm("the owner: \"it **bends** backwards\" at 34 degrees"),
            ),
        );
        c.titles.insert("D-09".into(), "Joints".into());
        c.titles.insert("world".into(), "The world".into());
        c
    }

    #[test]
    fn both_heading_forms_parse() {
        let d = parse_decisions(
            "# x\n\n### D-01 · A name · owner, 2026-10-23\n\nThe owner: \"let's call it this\".\n\n## D-31 — A barrel goes off (2026-11-01)\n\nbody\n",
        );
        assert_eq!(d.len(), 2);
        assert_eq!(
            (
                d[0].id.as_str(),
                d[0].title.as_str(),
                d[0].who.as_str(),
                d[0].date.as_str()
            ),
            ("D-01", "A name", "owner", "2026-10-23")
        );
        assert_eq!(d[0].quote.as_deref(), Some("let's call it this"));
        assert_eq!(
            (d[1].n, d[1].title.as_str(), d[1].date.as_str()),
            (31, "A barrel goes off", "2026-11-01")
        );
    }

    #[test]
    fn the_owner_s_words_are_his_own_quote() {
        let q = owner_quote(
            "The owner, asked about it (D-50's \"Found, not changed\"): \"yes, the \"anchor\" needs a\nmiddleground\". Then \"more\".",
        );
        assert_eq!(
            q.as_deref(),
            Some("yes, the \"anchor\" needs a middleground")
        );
        assert_eq!(owner_quote("No owner here: \"words words words\"."), None);
    }

    #[test]
    fn quotes_are_checked_and_numbers_must_be_quoted() {
        let c = ctx();
        let dir = |_: &str, _: &mut Sink| None;
        let st = Strict {
            page: "t",
            directive: &dir,
        };
        let mut s = Sink::default();
        let h = md(
            "It \"bends backwards\" [D-09], see [[world]].",
            0,
            &c,
            Some(&st),
            &mut s,
        );
        assert!(s.problems.is_empty(), "{:?}", s.problems);
        assert!(
            h.contains("<q class=\"v\">bends backwards</q><a class=\"d\" href=\"#/D-09\">D-09</a>"),
            "{h}"
        );
        let mut s = Sink::default();
        md(
            "It \"bends forwards\" [D-09] at 34 degrees, D-10.",
            0,
            &c,
            Some(&st),
            &mut s,
        );
        assert_eq!(s.problems.len(), 3, "{:?}", s.problems);
        let mut s = Sink::default();
        md(
            "\"at 34 … degrees\" [D-09] and `34` in code",
            0,
            &c,
            Some(&st),
            &mut s,
        );
        assert!(s.problems.is_empty(), "{:?}", s.problems);
    }

    #[test]
    fn sources_link_only_this_records_decisions() {
        let c = ctx();
        let mut s = Sink::default();
        let h = md(
            "D-09 and gmgof D-09 and its D-09, D-99",
            1,
            &c,
            None,
            &mut s,
        );
        assert_eq!(h.matches("href=\"#/D-09\"").count(), 1, "{h}");
    }

    #[test]
    fn lists_tables_and_nesting() {
        let c = ctx();
        let mut s = Sink::default();
        let h = md(
            "- **one** a\n  b\n  - inner\n\n  | a | b |\n  |---|---|\n  | 1 | 2 |\n- two\n\nafter",
            1,
            &c,
            None,
            &mut s,
        );
        assert!(
            h.starts_with("<ul><li><p><strong>one</strong> a b</p><ul><li>inner</li></ul>"),
            "{h}"
        );
        assert!(
            h.contains("<td>1</td>") && h.contains("<li>two</li></ul><p>after</p>"),
            "{h}"
        );
    }

    /// The tour (D-210): every quote of the owner's in a sentence, each addition with the decision it
    /// names, logs and names matched as counted.
    #[test]
    fn the_tour_reads_the_record() {
        let q = tour::owner_quotes(
            "The owner, 2026-11-01: \"first words here\"; \"and the second ones\". Then \"not his own words\".",
        );
        assert_eq!(q, vec!["first words here", "and the second ones"]);
        let src = "## D-1 — One (2026-11-01)\n\nIts words.\n\n## D-2 — Two (2026-11-02)\n\nBody.\n\n**D-1's addition (2026-11-03): later.** The owner: \"a later call of his\".\n\n**D-2's addition (2026-11-04): its own.** More.\n";
        let ds = parse_decisions(src);
        let all = tour::all_parts(&ds);
        assert_eq!(all[&1].len(), 2, "D-1 and the addition that names it");
        assert_eq!(all[&1][1].date, "2026-11-03");
        assert_eq!(
            tour::owner_quotes(&all[&1][1].text),
            vec!["a later call of his"]
        );
        assert_eq!(all[&2].len(), 2);
        assert!(tour::glob("crawl*", "crawl2-city-zombie.log"));
        assert!(tour::glob("bite/*", "bite/round2-a.log"));
        assert!(!tour::glob("bite/*", "bites.log"));
        assert!(tour::glob("spiderclimb*/*", "spiderclimb10/run.log"));
        assert!(tour::has_word("a tuk tuk on three wheels", "tuk tuk"));
        assert!(!tour::has_word("the sedans", "sedan"));
        assert_eq!(
            tour::mp4s("films `door-d.mp4` and train/runs/x/y.mp4."),
            vec!["door-d.mp4", "y.mp4"]
        );
        let dir = std::env::temp_dir().join(format!("wiki-tour-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("t.log");
        std::fs::write(&log, "walk (track): 24 envs\nit    1    0.01M    0.0 min    6352 sps\nit    2    1.50M    9.5 min    6352 sps\ndone\n").unwrap();
        let (m, mins, _) = tour::log_tail(&log).expect("a trainer's log");
        assert_eq!((m, mins), (1.5, 9.5));
        std::fs::write(&log, "not a trainer's log\n").unwrap();
        assert!(tour::log_tail(&log).is_none());
        std::fs::create_dir_all(dir.join("vehicles")).unwrap();
        std::fs::write(dir.join("vehicles/a.toml"), "").unwrap();
        let mut problems = Vec::new();
        tour::coverage(&dir, &[], &mut problems);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("vehicles/a.toml is on no tour page")),
            "{problems:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The wiki as the repo has it builds without a problem: every quote stands in its source,
    /// every link lands, every number is quoted.
    #[test]
    fn the_repo_s_wiki_has_no_problems() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let w = build(&root);
        assert!(w.problems.is_empty(), "{}", w.problems.join("\n"));
        assert!(w.pages.iter().any(|p| p.id == "home"));
    }
}
