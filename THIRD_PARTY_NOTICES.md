# Third-party notices

This repository's own code is MIT OR Apache-2.0 and its own art is all rights reserved
(`LICENSE.md`). The pieces below are other people's work and keep their own licences.

## Vendored code (`vendor/`)

- **Jolt Physics 5.6** (`vendor/oxijolt-sys/vendor/JoltPhysics`), by Jorrit Rouwe and
  contributors, MIT licence (`vendor/oxijolt-sys/vendor/JoltPhysics/LICENSE`).
  https://github.com/jrouwe/JoltPhysics. Carried with one change by this project: bodies are
  ordered by when they were added rather than by id (decisions.md, D-160).
  Its documentation stylesheet `doxygen-awesome.css` is by jothepro, MIT.
- **joltc** (`vendor/oxijolt-sys/vendor/joltc`), the C interface to Jolt, by Amer Koleci and
  contributors, MIT licence (`vendor/oxijolt-sys/vendor/joltc/LICENSE`).
- **oxijolt** and **oxijolt-sys** 1.2.0 (`vendor/oxijolt`, `vendor/oxijolt-sys`), Rust bindings
  to Jolt, MIT OR Apache-2.0 (their `Cargo.toml`), https://github.com/pockerhead/oxijolt.
  Carried with additions by this project (see the comment in the root `Cargo.toml`).

## Rust crates (Cargo.lock)

Fetched from crates.io at build time, not carried in the repository. 64 crates outside the
workspace, by licence expression (from `cargo metadata`, 2026-12-06):

- MIT OR Apache-2.0 (or the same with the order swapped, or `MIT/Apache-2.0`): 47, among
  them anyhow, glam, http, httparse, flate2, libc, log, serde, serde_json, sha1, tungstenite
- MIT: 7 (bytes, data-encoding, generic-array, simd-adler32, winnow 0.7 and 1.0, zmij)
- Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT: 2 (wasip2, wit-bindgen)
- BSD-2-Clause OR Apache-2.0 OR MIT: 2 (zerocopy, zerocopy-derive)
- 0BSD OR MIT OR Apache-2.0: 1 (adler2)
- Unlicense OR MIT: 1 (memchr)
- MIT OR Zlib OR Apache-2.0: 1 (miniz_oxide)
- MIT OR Apache-2.0 OR LGPL-2.1-or-later: 1 (r-efi)
- (MIT OR Apache-2.0) AND Unicode-3.0: 1 (unicode-ident)
- Zlib: 1 (zlib-rs)

All are permissive and compatible with distributing this code under MIT OR Apache-2.0.

## Web libraries

- **three.js** (MIT, https://threejs.org), loaded by the game page and the replay player
  from a CDN (`crates/play/web/index.html`, `demo/player/index.html`); not carried here.

## Motion capture (`clips/`, and walkers trained on it in `policies/`)

- **CMU Graphics Lab Motion Capture Database**, http://mocap.cs.cmu.edu. The walk, run,
  get-up, step-up and candidate clips named by subject and trial (`clips/README.md`).
  "The data used in this project was obtained from mocap.cs.cmu.edu. The database was created
  with funding from NSF EIA-0196217." Free for any use, including commercial, with that
  acknowledgement.
- **Male City Zombie** pack's animations (`walk-city-zombie*.gmcl`, `run-city-zombie*.gmcl`,
  `idle-city-zombie.gmcl`, `sleep-city-zombie.gmcl`), from the pack by Rikindle3D on
  OpenGameArt, published as CC0. The pack's walk is recorded as a Mixamo animation on the
  model's rig (`clips/README.md`).
- **LibreQuake** animations (`walk-lq-*.gmcl`, `run-lq-*.gmcl`), from the LibreQuake models'
  Blender sources, BSD-3-Clause (below).

## Models (`bodies/`)

Each body file is a model's mesh cut into fourteen parts with colours sampled from its
texture (`bodies/README.md` has the exact commands).

- **Male City Zombie** by Rikindle3D (OpenGameArt), CC0: `city-zombie`, `city-zombie-strong`,
  the cut bodies `city-zombie-one-leg`, `-no-legs`, `-one-arm`, `-no-arms` and `bodies/halves/`.
- **Evil Cyborg** (`CyborgLowPoly.fbx`) by Irondust (OpenGameArt), CC0: `evil-cyborg`, and
  refitted as `trooper-cyborg`.
- **Sci-fi soldier** by Irondust, CC0, https://opengameart.org/content/sci-fi-soldier:
  refitted as `trooper-enforcer`.
- **Simple Rigged Skeleton** ("Manny") by Gord Goodwin, CC0: refitted as `trooper-manny`.
- **LibreQuake** models (`zombie.mdl.blend`, `player.mdl.blend`), by the LibreQuake
  contributors, BSD-3-Clause, https://github.com/lavenderdotpet/LibreQuake: `lq-zombie`,
  `lq-player`. Their notice:

  > Copyright © 2019-2023 Contributors to the LibreQuake project. All rights reserved.
  >
  > Redistribution and use in source and binary forms, with or without modification, are
  > permitted provided that the following conditions are met:
  >
  > * Redistributions of source code must retain the above copyright notice, this list of
  >   conditions and the following disclaimer.
  > * Redistributions in binary form must reproduce the above copyright notice, this list of
  >   conditions and the following disclaimer in the documentation and/or other materials
  >   provided with the distribution.
  > * Neither the name of the LibreQuake project nor the names of its contributors may be
  >   used to endorse or promote products derived from this software without specific prior
  >   written permission.
  >
  > THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY
  > EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF
  > MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
  > COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
  > EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
  > SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
  > HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR
  > TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
  > SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

- The robots `trooper` and `trooper-bones` and the `witch` are drawn from primitives by this
  project's own scripts: the owner's, all rights reserved.

## In the history only

Earlier commits carry bodies that were cut and later dropped (`bodies/README.md` lists them
with their authors and terms): CC0 models by Wobble Blocks, nisu, Quaternius, XCVG and
Kenney; LibreQuake (BSD-3) models; and Half-Life and Counter-Strike player models from
GameBanana under their authors' own terms. The Quake shareware zombie (id Software) was
removed from the whole history before publication.
