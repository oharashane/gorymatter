//! A policy: the small network a learned body runs each decision. Observations in, joint
//! targets out. Plain `f32` loops in a fixed order, no fused multiply-add, so the same bytes
//! give the same answer on every machine that runs the simulation (rule 4). Hidden layers
//! are `tanh`; the output is `tanh` too, so every target is in [-1, 1] and the body scales
//! it to its joints' bounds.
//!
//! The file is the trainer's to write (`train/ppo.py`) and this to read: the magic `GMPL`,
//! `u32` version 4, `u32` observation width, `u32` action width, `u32` repeat (physics ticks
//! per decision), `u32` mode (`Mode`), `f32` share (how far a tracking correction may reach,
//! `motion::Tracker::share`), `u32` length and that many bytes of the clip's name (a path
//! under the repo, `procedural`, or empty for the task's own), `u32` length and that many
//! bytes of the body's name (a GMBD path under the repo, or empty for the capsule man;
//! version 4), `u32` layer count, then per layer `u32` rows
//! (outputs), `u32` cols (inputs), `rows*cols` little-endian `f32` weights row-major, and
//! `rows` biases. Version 1 had no mode and reads as `Mode::Targets`. The trainer folds its
//! observation normalisation into the first layer before writing.

use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub rows: usize,
    pub cols: usize,
    pub w: Vec<f32>,
    pub b: Vec<f32>,
}

/// What the policy's numbers mean to the body (`learn`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    /// Joint targets outright, zero the bind pose.
    #[default]
    Targets = 0,
    /// Corrections on top of the hand-written standing controller's targets: the
    /// stabilizer the owner asked about, bounded to a share of each joint's range.
    Residual = 1,
    /// Corrections on a reference motion (`motion::Clip`, chosen by the task), bounded to
    /// `motion::SHARE` of each joint's range; the observation carries the clip's phase and
    /// the last correction (`motion::TRACK_OBS_LEN`). The human-like influence.
    Track = 2,
}

impl Mode {
    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Mode::Targets),
            1 => Some(Mode::Residual),
            2 => Some(Mode::Track),
            _ => None,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "targets" => Some(Mode::Targets),
            "residual" => Some(Mode::Residual),
            "track" => Some(Mode::Track),
            _ => None,
        }
    }

    /// How wide an observation this mode reads.
    pub fn obs_len(self) -> usize {
        match self {
            Mode::Track => crate::motion::TRACK_OBS_LEN,
            _ => crate::learn::OBS_LEN,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Policy {
    pub obs_len: usize,
    pub act_len: usize,
    /// Physics ticks each decision is held for.
    pub repeat: u32,
    pub mode: Mode,
    /// A tracking policy's reach past its clip (`motion::Tracker::share`); 0.5 before
    /// version 3.
    pub share: f32,
    /// The clip a tracking policy was trained on, as `motion::Clip::from_name` reads it;
    /// empty for the task's own.
    pub clip: String,
    /// The body the policy was trained on, as `humanoid::Spec::from_name` reads it; empty
    /// for the capsule man (every policy before version 4).
    pub body: String,
    pub layers: Vec<Layer>,
}

const MAGIC: &[u8; 4] = b"GMPL";
const VERSION: u32 = 4;

impl Policy {
    /// Run it. `x.len()` must be `obs_len`; the output is `tanh`-bounded.
    pub fn act(&self, x: &[f32]) -> Vec<f32> {
        debug_assert_eq!(x.len(), self.obs_len, "a policy fed the wrong width");
        let mut cur: Vec<f32> = x.to_vec();
        for layer in &self.layers {
            debug_assert_eq!(cur.len(), layer.cols);
            let mut next = Vec::with_capacity(layer.rows);
            for r in 0..layer.rows {
                let row = &layer.w[r * layer.cols..(r + 1) * layer.cols];
                let mut acc = layer.b[r];
                for (w, v) in row.iter().zip(cur.iter()) {
                    acc += w * v;
                }
                next.push(acc.tanh());
            }
            cur = next;
        }
        cur
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        for v in [
            VERSION,
            self.obs_len as u32,
            self.act_len as u32,
            self.repeat,
            self.mode as u32,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&self.share.to_le_bytes());
        out.extend_from_slice(&(self.clip.len() as u32).to_le_bytes());
        out.extend_from_slice(self.clip.as_bytes());
        out.extend_from_slice(&(self.body.len() as u32).to_le_bytes());
        out.extend_from_slice(self.body.as_bytes());
        out.extend_from_slice(&(self.layers.len() as u32).to_le_bytes());
        for l in &self.layers {
            out.extend_from_slice(&(l.rows as u32).to_le_bytes());
            out.extend_from_slice(&(l.cols as u32).to_le_bytes());
            for v in l.w.iter().chain(l.b.iter()) {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut at = 0usize;
        let take = |at: &mut usize, n: usize| -> Result<&[u8], String> {
            let s = bytes
                .get(*at..*at + n)
                .ok_or_else(|| format!("policy: truncated at byte {}", *at))?;
            *at += n;
            Ok(s)
        };
        let u32_at = |at: &mut usize| -> Result<usize, String> {
            let s = take(at, 4)?;
            Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize)
        };
        if take(&mut at, 4)? != MAGIC {
            return Err("policy: not a GMPL file".into());
        }
        let version = u32_at(&mut at)?;
        if version == 0 || version > VERSION as usize {
            return Err(format!(
                "policy: version {version}, this reads 1 to {VERSION}"
            ));
        }
        let obs_len = u32_at(&mut at)?;
        let act_len = u32_at(&mut at)?;
        let repeat = u32_at(&mut at)? as u32;
        let mode = if version == 1 {
            Mode::Targets
        } else {
            let code = u32_at(&mut at)? as u32;
            Mode::from_code(code).ok_or_else(|| format!("policy: mode {code}"))?
        };
        let (share, clip) = if version >= 3 {
            let s = take(&mut at, 4)?;
            let share = f32::from_le_bytes([s[0], s[1], s[2], s[3]]);
            if !(0.0..=1.0).contains(&share) {
                return Err(format!("policy: a share of {share}"));
            }
            let len = u32_at(&mut at)?;
            if len > 256 {
                return Err(format!("policy: a clip name of {len} bytes"));
            }
            let name = std::str::from_utf8(take(&mut at, len)?)
                .map_err(|_| "policy: the clip name is not UTF-8".to_string())?
                .to_string();
            (share, name)
        } else {
            (crate::motion::SHARE, String::new())
        };
        let body = if version >= 4 {
            let len = u32_at(&mut at)?;
            if len > 256 {
                return Err(format!("policy: a body name of {len} bytes"));
            }
            std::str::from_utf8(take(&mut at, len)?)
                .map_err(|_| "policy: the body name is not UTF-8".to_string())?
                .to_string()
        } else {
            String::new()
        };
        let n = u32_at(&mut at)?;
        if n == 0 || n > 16 {
            return Err(format!("policy: {n} layers"));
        }
        if repeat == 0 || repeat > 60 {
            return Err(format!("policy: a repeat of {repeat}"));
        }
        let mut layers: Vec<Layer> = Vec::with_capacity(n);
        for _ in 0..n {
            let rows = u32_at(&mut at)?;
            let cols = u32_at(&mut at)?;
            if rows == 0 || cols == 0 || rows > 4096 || cols > 4096 {
                return Err(format!("policy: a layer of {rows}x{cols}"));
            }
            let floats = |at: &mut usize, n: usize| -> Result<Vec<f32>, String> {
                let s = take(at, n * 4)?;
                Ok(s.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|c| f32::from_le_bytes(*c))
                    .collect())
            };
            let w = floats(&mut at, rows * cols)?;
            let b = floats(&mut at, rows)?;
            let expect = layers.last().map_or(obs_len, |p| p.rows);
            if expect != cols {
                return Err(format!(
                    "policy: a layer of {cols} inputs where {expect} were coming"
                ));
            }
            layers.push(Layer { rows, cols, w, b });
        }
        if layers.last().map(|l| l.rows) != Some(act_len) {
            return Err(format!(
                "policy: the last layer gives {} numbers, the header says {act_len}",
                layers.last().map_or(0, |l| l.rows)
            ));
        }
        if at != bytes.len() {
            return Err(format!("policy: {} bytes after the end", bytes.len() - at));
        }
        Ok(Self {
            obs_len,
            act_len,
            repeat,
            mode,
            share,
            body,
            clip,
            layers,
        })
    }

    /// The clip this policy tracks, loaded, when it names one.
    pub fn clip_handle(&self) -> Result<Option<crate::motion::Clip>, String> {
        crate::motion::Clip::from_name(&self.clip)
    }

    /// The body this policy drives, loaded: the capsule man unless it names another.
    pub fn body_handle(&self) -> Result<std::sync::Arc<crate::humanoid::Spec>, String> {
        crate::humanoid::Spec::from_name(&self.body).map_err(|e| e.to_string())
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::from_bytes(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny() -> Policy {
        Policy {
            obs_len: 3,
            act_len: 1,
            repeat: 2,
            mode: Mode::Residual,
            share: crate::motion::SHARE,
            body: String::new(),
            clip: String::new(),
            layers: vec![
                Layer {
                    rows: 2,
                    cols: 3,
                    w: vec![0.5, -0.25, 0.0, 0.1, 0.2, 0.3],
                    b: vec![0.05, -0.05],
                },
                Layer {
                    rows: 1,
                    cols: 2,
                    w: vec![1.0, -1.0],
                    b: vec![0.0],
                },
            ],
        }
    }

    #[test]
    fn a_forward_pass_is_the_arithmetic_by_hand() {
        let p = tiny();
        let x = [1.0f32, 2.0, -1.0];
        let h0 = (0.5 * 1.0 + -0.25 * 2.0 - 0.0 + 0.05f32).tanh();
        let h1 = (0.1 * 1.0 + 0.2 * 2.0 - 0.3 + -0.05f32).tanh();
        let y = (h0 - h1).tanh();
        let out = p.act(&x);
        assert_eq!(out.len(), 1);
        assert!((out[0] - y).abs() < 1e-6, "{} vs {y}", out[0]);
    }

    #[test]
    fn bytes_round_trip() {
        let p = tiny();
        let q = Policy::from_bytes(&p.to_bytes()).unwrap();
        assert_eq!(p, q);
        assert!(Policy::from_bytes(b"nope").is_err());
        let mut cut = p.to_bytes();
        cut.truncate(cut.len() - 3);
        assert!(Policy::from_bytes(&cut).is_err());
        let mut long = p.to_bytes();
        long.push(0);
        assert!(Policy::from_bytes(&long).is_err());
    }
}
