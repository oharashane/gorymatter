//! Triage switches (D-214; the owner, 2026-12-04, back after two weeks of landings: "it's a mess.
//! i asked for too much / everything is glitchy, buggy, stuttery, and not fun", and "don't revert
//! anything yet, let's just work through systematically and see what features could be toggled or
//! feature flagged, or commented or temporarily so we can isolate").
//!
//! Every switch is a row of the settings' "Triage" group and at its default changes nothing. This
//! file holds what the vehicle files' switches need: the numbers the files had on 2026-11-14
//! (stable 4a9cadf9), taken from the files of that commit, put back over a loaded file by
//! `untune` when a switch is off. The files themselves are left as they are.

use gmat::vehicle::VehicleFile;

/// Which of the cars' changes a file is made with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cars {
    /// D-204's springs that carry the whole car.
    pub(crate) springs: bool,
    /// D-204's tyres pushing at their treads' middles.
    pub(crate) tread_middle: bool,
    /// D-202's sprung bumpers.
    pub(crate) bumpers: bool,
}

impl Cars {
    /// As the server's settings have them (all on in a test, which never serves).
    pub(crate) fn now() -> Cars {
        use crate::settings::{K, now};
        Cars {
            springs: now(K::CarSprings) >= 0.5,
            tread_middle: now(K::TreadMiddle) >= 0.5,
            bumpers: now(K::SprungBumpers) >= 0.5,
        }
    }
}

/// The springs of 2026-11-14 (4a9cadf9's files): the file's `name` (jeep2's is its long one), `wheels.attach` (m) and
/// `wheels.frequency` (Hz); none had a `front_frequency`.
const SPRINGS: [(&str, f32, f32); 5] = [
    ("sedan", 0.0, 1.6),
    ("hatch", 0.0, 1.7),
    ("police", 0.0, 1.9),
    ("muscle", 0.0, 1.7),
    ("open-top jeep, v2", -0.1, 1.3),
];

/// The bumpers' crush depths of 2026-11-14 (4a9cadf9's files, m): the file's `name`, its front bumper's
/// and its rear's. Each had no slide.
const BUMPERS: [(&str, f32, f32); 9] = [
    ("sedan", 0.45, 0.35),
    ("cab", 0.42, 0.34),
    ("hatch", 0.35, 0.3),
    ("mini", 0.24, 0.2),
    ("muscle", 0.45, 0.35),
    ("police", 0.45, 0.35),
    ("saloon", 0.42, 0.35),
    ("cargo van", 0.35, 0.25),
    ("wagon", 0.45, 0.35),
];

/// A loaded file (before the game's tune) with the changes that are off taken out: the numbers of
/// 2026-11-14 at the size the file was made at. With every one on, the file as loaded.
pub(crate) fn untune(file: &mut VehicleFile, cars: Cars) {
    let at = file.made_at();
    if !cars.springs
        && let Some(&(_, attach, frequency)) = SPRINGS.iter().find(|(m, _, _)| *m == file.name)
    {
        file.wheels.attach = attach * at;
        file.wheels.frequency = frequency;
        file.wheels.front_frequency = None;
    }
    if !cars.tread_middle {
        file.wheels.tread_middle = false;
    }
    if !cars.bumpers
        && let Some(&(_, front, rear)) = BUMPERS.iter().find(|(m, _, _)| *m == file.name)
    {
        for (id, depth) in [("front_bumper", front), ("rear_bumper", rear)] {
            if let Some(p) = file.panels.iter_mut().find(|p| p.id == id)
                && p.slide.take().is_some()
                && let Some(c) = p.crush.as_mut()
            {
                c[0] = depth * at;
            }
        }
    }
}
