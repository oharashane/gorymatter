//! A scene's runs. The owner marks each scene on the lab page by its manifest id, so a
//! recording that differs from the one last listed under its name is a new run with a name
//! of its own (`crowd-everyone-run2`, titled "… · run 2"): his mark on the last run does not
//! pass to it. Recording a scene again with nothing changed gives the same bytes (the scenes
//! are deterministic), so it keeps its name and his mark. The replay file keeps the scene's
//! base name, so a new run takes the old one's place in the demo.

use std::collections::HashMap;
use std::path::Path;

/// What the manifest lists under a scene's base name: its run and its replay's digest (none
/// for a scene listed before runs were kept).
pub struct Listed {
    pub run: u32,
    pub digest: Option<String>,
}

/// The base name of a manifest entry: its `base`, or its id if it has none.
pub fn base_of(scene: &serde_json::Value) -> &str {
    scene["base"]
        .as_str()
        .or(scene["id"].as_str())
        .unwrap_or("")
}

/// The scenes in `dir/manifest.json`, by base name.
pub fn listed(dir: &Path) -> HashMap<String, Listed> {
    let mut out = HashMap::new();
    for s in scenes(dir) {
        out.insert(
            base_of(&s).to_string(),
            Listed {
                run: s["run"].as_u64().unwrap_or(1) as u32,
                digest: s["digest"].as_str().map(String::from),
            },
        );
    }
    out
}

/// The scenes in `dir/manifest.json`, none if it is missing or unreadable.
pub fn scenes(dir: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(dir.join("manifest.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v["scenes"].as_array().cloned())
        .unwrap_or_default()
}

/// Writes `dir/manifest.json`, one scene a line.
pub fn write_manifest(dir: &Path, scenes: &[serde_json::Value]) -> std::io::Result<()> {
    let lines: Vec<String> = scenes.iter().map(|s| s.to_string()).collect();
    std::fs::write(
        dir.join("manifest.json"),
        format!("{{\"scenes\":[{}]}}\n", lines.join(",\n")),
    )
}

/// A file's digest: 64-bit FNV-1a, in hex.
pub fn digest(path: &Path) -> std::io::Result<String> {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in std::fs::read(path)? {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    Ok(format!("{h:016x}"))
}

/// The run a new recording is: the listed run when its replay is the same as the listed
/// one's, the next when not. `before` is the digest of the file the recording replaced, for
/// a listing with no digest of its own.
pub fn run_of(listed: Option<&Listed>, before: Option<&str>, now: &str) -> u32 {
    match listed {
        None => 1,
        Some(l) => {
            if l.digest.as_deref().or(before) == Some(now) {
                l.run
            } else {
                l.run + 1
            }
        }
    }
}

/// A run's id: the base name for the first run, `<base>-run<n>` after.
pub fn id(base: &str, run: u32) -> String {
    if run <= 1 {
        base.to_string()
    } else {
        format!("{base}-run{run}")
    }
}

/// A run's title: the scene's for the first run, "<title> · run <n>" after.
pub fn title(title: &str, run: u32) -> String {
    if run <= 1 {
        title.to_string()
    } else {
        format!("{title} · run {run}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_recording_is_the_next_run_and_the_same_one_keeps_its_run() {
        let l = Listed {
            run: 2,
            digest: Some("aa".into()),
        };
        assert_eq!(run_of(Some(&l), None, "aa"), 2);
        assert_eq!(run_of(Some(&l), Some("bb"), "bb"), 3);
        assert_eq!(run_of(None, Some("aa"), "bb"), 1);
        // Listed before runs were kept: the replaced file says whether it changed.
        let old = Listed {
            run: 1,
            digest: None,
        };
        assert_eq!(run_of(Some(&old), Some("aa"), "aa"), 1);
        assert_eq!(run_of(Some(&old), Some("aa"), "bb"), 2);
        assert_eq!(id("crowd", 1), "crowd");
        assert_eq!(id("crowd", 3), "crowd-run3");
        assert_eq!(title("A crowd", 2), "A crowd · run 2");
    }
}
