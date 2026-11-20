# Four physical-realism proposals

2026-11-18. Research only: nothing in the game changed. Every number here was either measured today on master b0e5e5e (play's and gmat's tests, one run each unless I say otherwise, on a machine shared with four building agents) or comes from a recorded decision, with its D-number. Agent-day sizes and anything marked *guess* are my estimates.

## Summary

| Proposal | Recommendation | Size (guess) | First step |
|---|---|---|---|
| 1. Soft-body cars | Don't widen the beam jeeps to every car. Build a hybrid: a rigid Jolt cabin and wheels, with beam crumple zones at the nose and tail. Before that, add a cheap outside crash view so you can see the damage that's already there. | View: 1–2 days. Hybrid pilot on the sedan: 10–15 days, then 2–3 days per model | An outside crash view, plus a crash-pulse test as the bar the hybrid must beat |
| 2. Physical bullets | Yes. Rounds become swept segments stepped each tick, with travel time, gravity and ricochet off hard surfaces at shallow angles. The page draws a moving tracer from one event. Recoil comes from the round's impulse. | 4–6 days | Rounds that travel, behind a setting, with the gun tests adjusted |
| 3. Sword cuts along its path | Yes, in two steps. First, limbs and the neck are cut where the blade's plane passes, with capped faces. Second, torso cuts. The server sends the cut plane, not the mesh. | 5–7 days, then 4–6 | A forearm cut mid-way, capped and bleeding |
| 4. Wheel off, bent axle | Yes, for the Jolt cars. A hard sideways jolt at a hub bends that wheel. A harder one, or the corner torn off, knocks the wheel off as its own rolling body. | 3–5 days | The bent axle from a side hit, which today does nothing |

The jeep "doesn't feel different" because it doesn't. Measured into the same wall, the v4 jeep loses speed like the rigid cars do, and the rigid cars already crumple their noses as far. The cabin never bends in any of them, and you only see it all from the driver's seat.

---

## 1. Soft-body physics for all cars

### What exists

| Step | What it is | Recorded numbers |
|---|---|---|
| D-24/D-25 survey → crumple | You chose crumple zones, bending panels, and wheel and engine damage ("dents i don't care about"). Jolt's own soft bodies were ruled out because they spring back. | Sedan into a wall at 31 mph (50 km/h): nose crushed 0.3–0.5 m (0.13 before), 20 g (27 before). Crushed corner toes its wheel out up to 7°. |
| D-27 frame, v2 jeep | Frame ends that bend and stay bent. A bent end turns its wheels by 0.35 of the bend. | After a 28 mph corner hit, backing 4 s turned it 55° (17° before) |
| D-32 sheet metal | jeep2's bonnet is a real Jolt soft body, rebuilt in its new shape so the crush stays | 0.13 ms a step per sheet. At 31 mph its points passed through the firewall and blew up, so the sheet doesn't touch its own car. |
| D-39/D-40 v3 jeep | BeamNG-style points and beams on its own solver, 40 substeps a tick. You: "a simplified 10-20% of one". | 159 points, 718 beams; 0.35–0.50 ms a tick alone |
| D-46 v4 jeep | Ladder frame, crumple kept to the first 40 cm, protected engine (you found the v3 too easily damaged and stuck) | 169 points, 795 beams. Wall at 31 mph: nose 0.40 m shorter, engine whole. |
| D-60 handling | The beam jeeps fishtailed; fixed by bracing the hubs, D-26's rear grip and a road tyre's slip | Now 177 points, 839 beams |
| D-71 | Beam cars hit loose things by their mass; fail-safes stop wrecks exploding | Plowed broadside at 37 mph it still tears 67 beams |
| D-168 sleep | Parked beam jeeps sleep | Both beam jeeps' solver: 1.48 ms a tick awake, 0.06 ms asleep |

### Why the v4 jeep doesn't feel different (measured today)

Each car drove square into a wall on a bare floor with a driver in the seat (play test, branch `proposals`). It was sent at the speed in the first column and coasted 12 m in gear, so each met the wall a little slower. "Lost" is the speed lost in a quarter second: the number the game uses to decide whether a crash kills the driver (D-77/D-171).

| Sent at | Car | Met the wall at | Lost in 0.25 s | Seat's hardest jolt | Bounced back at | What visibly moved |
|---|---|---|---|---|---|---|
| 19 mph | jeep (rigid) | 16 mph | 16 mph | 11 g | 1 mph | bumper back 0.31 m; 4 of 25 panels moved over 5 cm |
| | jeep2 (rigid + sheet) | 15 mph | 14 mph | 7 g | 4 mph | bumper back 0.38 m |
| | sedan | 15 mph | 14 mph | 10 g | 4 mph | bumper back 0.30 m, 2 panels off |
| | **v4 jeep (beams)** | 12 mph | 11 mph | 22 g | 7 mph | nose 0.03 m shorter; 12 of 177 points moved over 5 cm |
| 31 mph | jeep | 29 mph | 29 mph | 15 g | 3 mph | bumper back 0.43 m; 6 panels over 20 cm |
| | jeep2 | 29 mph | 28 mph | 17 g | 6 mph | bumper back 0.48 m; 13 panels over 20 cm |
| | sedan | 29 mph | 27 mph | 18 g | 5 mph | bumper back 0.46 m; 3 panels off |
| | **v4 jeep** | 25 mph | 22 mph | 33 g | 8 mph | nose 0.24 m shorter; 4 points over 20 cm |
| 43 mph | jeep | 38 mph | 37 mph | 35 g | 3 mph | bumper back 0.42 m; 2 panels off |
| | jeep2 | 39 mph | 35 mph | 20 g | 8 mph | bumper back 0.49 m |
| | sedan | 42 mph | 40 mph | 23 g | 11 mph | bumper back 0.53 m |
| | **v4 jeep** | 39 mph | 35 mph | 36 g | 8 mph | nose 0.43 m shorter; 53 points over 20 cm; engine dead |

What this says:

- **The crash pulse is the same.** At the same impact speed (about 39 mph) the v4 lost 35 mph in a quarter second and the rigid jeeps 35–37. D-171's table shows the same pattern: a wall at 31 mph cost the v4 26 mph (42 km/h) in a quarter second and the sedan 29 mph (46 km/h). Both kill the driver.
- **It's harsher, not softer.** The v4's seat jolt is higher (22–36 g against 7–35 g). At low speed it bounces off the wall harder (7–8 mph against 1–6), as D-46 found: its stronger nose "stores more before it gives". At about 40 mph the sedan bounces harder (11 mph). (The v4's seat sits on frame points that tremble, which adds to its peak.)
- **It doesn't crumple more.** The Jolt cars' crush panels push their bumpers back 0.3–0.5 m at every speed. The v4's nose went back less at 12 and 25 mph and about the same at 39 mph. That's deliberate: at your request, D-46 kept its crumple to the first 40 cm and protected the engine.
- **The cabin never bends in any of them.** The Jolt chassis is one rigid body, and the v4's ladder frame tore no beam in any of these runs.
- **You see it from the driver's seat.** The game is first person (only the helicopter has a chase view), so a nose crumpling 0.4 m happens below the bonnet line, out of view.

The soft body is real (53 of 177 points moved more than 20 cm at 39 mph), but it's tuned to behave like the rigid cars, and you can't see it from where you sit.

### What a full soft-body car would take

| Item | Measured or recorded | For all cars |
|---|---|---|
| Size | v4: 177 points, 839 beams, 112 drawn faces | *Guess:* about 200–300 points for a car this detailed. A full BeamNG car is several times that. |
| Solver cost, one car alone (gmat, best of 3) | Standing 0.65 ms a tick, driving 0.72, two head-on 1.77 (both) | Cost grows with points × beams × 40 substeps |
| Solver cost in the game, loaded machine | Driving: 1.47 ms mean, 1.04 median, 3.9 at the 95th percentile. In the crashes: 1.3–1.4 ms mean in one run and 4.3–5.8 in another, while other agents were building. | The whole game step was 6.3–7.4 ms (the budget is 16.7 ms at 60 ticks a second) |
| How many are awake | 72 vehicles in the town; parked ones sleep (D-168) | Moving at any time: 2 police cars and 2 bikes (D-191), a cruising cab, the trash and tow trucks, players' cars. *Guess:* 6–10. At 0.7–1.5 ms each that's 4–15 ms more a tick: over budget unless cars step in parallel. |
| Parallel stepping | The solver is single-threaded. Cars touching each other are stepped together (D-40). | Cars that aren't touching can step on separate cores and still be deterministic (rule 4). This is needed before more than a few soft cars. |
| Jolt interplay | Beam cars aren't in Jolt's world (D-39). Each system that touches a car had to be redone for them or skipped: the wand and sword (D-43), loose things (D-71), sleep (D-168). Still missing: rounds don't hit them (D-71, D-168), the rope (D-79), fire (D-188), flats (D-165), the tearing seats of D-171, D-172's doors, kits, glass. | Every car would lose all of these until each is redone for points. This is the biggest cost. |
| Networking | A moving beam car's points are sent each snapshot: 6 bytes a point, about 1.1 kB for the v4. A moving Jolt car sends 30 bytes per body, about 0.8–1.2 kB for 26–40 bodies. Measured total snapshot in these crashes: 6.6–7.9 kB with the v4, 7.1–8.3 kB with the rigid cars. | About the same per car. A bigger car scales with its points; sending only points that bent relative to the frame would cut it. |
| The page | A beam car is one mesh over its points, unique to that car | Every car would be its own mesh (no instancing, D-67). The triangle counts are low. |
| Tyres | Beam cars have their own tyres (a ray, a spring, a slip curve). D-60 needed three fixes to stop them fishtailing. | All the Jolt car tuning (D-26 grip, D-110 shared grip, D-111 treads, D-165 flats) would need porting |
| Damage that changes handling | Comes for free from the geometry: the v3 offset at 31 mph turned its axle 4° (D-40) | Free with beams. Jolt cars fake it today (D-25, D-27). |

### Options, cheapest to fullest

| Option | What you'd see and feel | Cost per tick | Risk | Size (guess) |
|---|---|---|---|---|
| A. Outside crash view | After a hard crash the camera swings outside for a moment, so you see the crushed nose, panels off and bent frame that the cars already have. Optionally a short replay. | Nothing on the server | Low | 1–2 days |
| B. Deforming skin on Jolt cars | The drawn body folds where the crush panels and frame went, not just pieces sliding back. Physics unchanged. | Page only | Low. It's closer to "dents", which you said you didn't care about (D-25). | 4–6 days |
| C. Hybrid: rigid cabin, beam crumple zones | The nose and tail are beam lattices fixed to the Jolt chassis. They wrap round poles, fold and tear. Their crush sets the crash pulse, so it can be longer and softer with less bounce. Wheels, doors, seats, glass, flats, guns, fire and kits all keep working because the cabin and wheels are still Jolt. | About 0.3–0.5 ms per awake car (*guess*: about half the v4's points) | Medium. The coupling between beams and the Jolt body has to be stable; D-32's sheet blew up at 31 mph. | Framework and sedan pilot 10–15 days, then 2–3 days per model |
| D. Full BeamNG-style cars for all | Everything bends, the cabin too, with handling coming from the bent geometry | 0.7–1.5 ms+ per awake car, plus parallel stepping | High. Every Jolt-car feature redone; handling re-tuned for each car. | 30–60 days |

### Recommendation and staged plan

Go with C, and do A first because it's cheap and partly answers "doesn't feel different". Keep the v3 and v4 jeeps as they are, as the full-beam lab cars.

1. **A, the outside crash view** (1–2 days). Also add a play test that records every car's crash pulse (the seat's g over time, the bounce, the nose crush). That gives the hybrid a measured bar to beat.
2. **Hybrid nose on the sedan** (5–7 days). A beam lattice in front of the cabin, fixed to the Jolt chassis, its forces fed back into it. Compared on the same wall and pole runs against today's sedan.
3. **Tail and sills** (3–4 days): rear hits and side hits at bumper height.
4. **Roof crush on a rollover** (2–3 days).
5. **Every car from its data file** (2–3 days each, or batches): the lattice described in the vehicle file.
6. **Parallel stepping** once more than about 4 soft cars are awake at a time (3–5 days).

---

## 2. Physical bullets

### What the guns do today

- **Rounds are instant.** A round is a ray from the eye along the sights, out to the gun's reach: 120 m for the pistol, 500 m for the rifle, 80 m for the shotgun. It hits on the tick of the click: no travel time, no drop (D-65: "Not yet: rounds that fall or take time to arrive"). Glass lets it through (D-84); a tyre goes flat (D-165).
- **What a round does is its momentum.** Pistol 45 N·s, rifle 160, a pellet 20 (D-66). That's about 15–20 times a real round's (a 9 mm is about 3 N·s): they're game numbers, so a hit knocks a zombie and takes a limb.
- **Recoil.** The view kick is a fixed throw on the page: 0.049 rad for the pistol, 0.115 rifle, 0.170 shotgun, with part of it kept (D-35, D-66). On the server, your body is pushed back by the round's momentum over your 80 kg (0.56 m/s for the pistol, 2.0 rifle). The shotgun gets a set 6.5 m/s because you asked for more.
- **"Ricochet" today is only sparks**; the round stops where it hits.
- **Others see a tracer**: a line drawn for 80 ms from one "shot" event.

### The proposal

- **Rounds that fly.** Each round is stepped every tick as a short segment along a falling path: position plus velocity times dt, with gravity. The hit tests are the same as today's, just on that segment. A round lives until it hits something, runs past its reach, or drops below the ground.
- **Speeds and drop.** Computed from the physics, not measured. Real muzzle speeds: pistol 360 m/s, rifle 850 m/s, pellets 400 m/s.

| Gun, range | Travel time | Drop | How far a running player (8 m/s, D-66) moves meanwhile |
|---|---|---|---|
| pistol, 25 m | 0.07 s | 2 cm | 0.6 m |
| pistol, 50 m | 0.14 s | 9.5 cm | 1.1 m |
| pistol, 100 m | 0.28 s | 38 cm | 2.2 m |
| rifle, 100 m (the range's far lane) | 0.12 s | 7 cm | 0.9 m |
| rifle, 500 m | 0.59 s | 1.7 m | 4.7 m |
| shotgun pellet, 25 m | 0.06 s | 2 cm | 0.5 m |

  At real speeds, drop hardly shows inside the town, but travel time does at range against moving targets. Slower "game" rounds (say 150 m/s) would show a visible arc and lead. That's a feel choice: question 2.
- **Ricochet.** On a hard surface (a car's metal, the town's concrete and asphalt, steel plates), a round coming in shallower than a critical angle glances off. It reflects, loses speed and goes on as a new segment. Steeper than that, it stops and sparks as now. Flesh, wood and glass never ricochet. *Guess* for the numbers until measured in the game: critical angle about 15° on steel and 10° on concrete, keeping 50–70% of its speed. A spent round hitting a zombie still carries its remaining momentum. The town's static ground has no material today, so it would count as concrete.
- **Recoil from the impulse.** Your body takes the round's momentum times a gas factor of about 1.5 (*guess*, from real guns). With the game's momentum numbers that's 0.84 m/s for the pistol (0.56 today) and 4.5 m/s for a shell (6.5 today, which you asked for). So the physical numbers are close to today's; we'd keep the shotgun's 6.5 as a stated exception. The view kick would come from the same impulse turning the gun about your grip against the arm's spring (D-24's swing), not from a fixed throw per gun. Players' bodies are posed, not ragdolls (D-27), so "on the arm" means the drawn arm and the view.

### Cost (measured today in the town, 72 vehicles, 1000 rays)

| | Jolt's ray alone | The round's whole path (players, robots, tyres, glass) |
|---|---|---|
| 120 m (a pistol round today) | 1.9–6.3 µs | 35 µs |
| 500 m (a rifle round today) | 1.9 µs | 42 µs |
| 6 m (one tick of a pistol round at 360 m/s) | 3.6 µs | 32 µs |
| 14 m (one tick of a rifle round) | 0.8 µs | 48 µs |

Most of the cost is the checks against every tyre, robot and player, not Jolt's ray. Over a pistol round's 20 ticks that's about 0.6 ms of work, about 35 µs per round per tick. A shotgun shell is 12 pellets × about 35 µs for about 12 ticks. Checking only the tyres and robots near the segment would cut most of that. *Guess:* 10 rounds in the air cost under 0.1 ms a tick.

### Networking

One "shot" event as today, also carrying each round's start and velocity, and an "impact" event (or "ricochet") where it ends. Every page flies the tracer along the same arc itself, so there's nothing sent per tick. Others see it as they see tracers now.

### What changes in hit detection and the tests

- Hits on players are judged against their bodies at the tick the segment reaches them, not at the click. There's no lag compensation today, so a far target that moves can now be missed.
- Tests that assume an instant hit need a few ticks of waiting: `what_a_shot_does_to_a_zombie`, `how_far_the_shotgun_gibs`, `the_range_targets_struck`, the tyres tests, `the_round_goes_where_the_sights_were_at_the_click`, and the rifle's laser test (the laser is instant and the round falls below it). About 38 places in the code shoot.
- D-65's "0.0 cm at 10, 25 and 50 m" becomes a zero at one distance plus drop elsewhere, so the sights need a zero range.
- Mounted guns (D-163) share the path, so they'd fly too.

**Recommendation:** build it behind a world setting that's on by default for you to try: rounds that fly, gravity, ricochet, recoil from the impulse. 4–6 days.

---

## 3. The sword cutting along its path

### What happens now

- The blade is 9 points from the hand to the tip. Each tick, each point's sweep since the last tick is a ray, and the sweep together is a sheet (D-43 uses it to cut beam-car beams).
- When a ray hits a zombie's part, that whole part and everything below it comes off at the joint above. A forearm hit takes it off at the elbow. The trunk (pelvis, abdomen, chest) is never cut, only struck (`strike_at`).
- A cut rebuilds the zombie's ragdoll from its body file with those parts marked cut, and the piece is made as its own ragdoll (`cut_body`). A lost leg makes a city zombie crawl (D-55).
- The page draws each part as its own rigid mesh: about 140 faces on average, 218 at most, as sent. The stump is the open end of the part above, with D-88's spurts.

### What it would take

1. **The plane**: the blade's sweep this tick (its line from hand to tip and the way it moved) gives the cut plane directly.
2. **Splitting the part**: the struck part's capsule is cut at the plane. The near piece stays on the zombie, shortened; the far piece goes with what hangs below it. Each gets its share of the mass. This fits today's rebuild: the new body file has that part's shape and mesh changed instead of the part marked cut.
3. **The mesh**: every triangle is cut by the plane. The cut edges make a loop, which is filled as a cap: flesh red with a bone disc. Body meshes are flat-shaded triangle lists, so cutting 200 faces is trivial work (*guess*: microseconds).
4. **Server and page split**: the server sends the plane, not the meshes. One part's mesh as JSON is 52 kB on average and 80 kB at most (measured), so two new meshes per cut would be over 100 kB. Instead the page cuts its own copy from a cut event of about 40 bytes, and the replay recorder keeps the same event.
5. **Blood**: D-88's spurts come from the cap's middle instead of the joint, plus a spray along the blade.
6. **The brain**: a limb cut anywhere counts as that limb lost for the crawl rules. A shin cut mid-way crawls like a lost leg (the walk policies were trained on whole bodies).

### Options

| Option | You'd see | Cost | Risk | Size (guess) |
|---|---|---|---|---|
| A. Limbs and neck where the blade passes | A forearm cut halfway, a thigh cut low, the head off at the blade's angle; capped faces, stumps pumping | Same as today's cut (one rebuild) | Low to medium | 5–7 days |
| B. A + torso | A zombie cut in half at the waist or across the chest. The top half could try the legless crawl the city zombie already has (untested on half a body). | One more rebuild | Medium: halves of a trained body behave unpredictably | +4–6 days |
| C. Anything, any number of times | One stroke through an arm and the chest together, slicing a piece again, exact collision pieces from the mesh | More pieces in the world | High | 15+ days |

**Recommendation:** A, then B. C only if A and B leave you wanting it.

---

## 4. Knocking a wheel off, bending an axle (Jolt cars)

### What exists

- **Flats are done** (D-165). Round or blade, glass now and then, the bare rim at speed, fixed by hand or at the bay.
- **A crushed corner already bends its wheel** (D-25): it moves the wheel back by 0.4 of the crush and toes it out up to 7°. A bent frame end turns its axle's wheels by 0.35 of the bend (D-27). Measured then: after a 28 mph corner hit, backing 4 s turned 17° against 0.2° whole. This covers the sedan family, the jeeps and the pickup and van's front wings, but no others.
- **The beam jeeps bend their own axles** from their geometry (D-40: the front axle turned 4° in an offset hit).
- **What Jolt allows.** A Jolt wheel is a cast, not a body (D-165). Its place, its forward direction, its tyre (radius, grip, drag) and its suspension lengths can all be changed while driving (the vendored `set_wheel_geometry`, `set_tyre`, `set_suspension_lengths`). A wheel can't be removed from the vehicle, but it can be made to touch nothing. Camber can be drawn, but Jolt's tyre makes no force from camber, so camber is looks only. Toe is real: it steers the tyre.

### Measured today: knocks at the sedan's hub

The hub's hardest jolt over three ticks, across the car and along it:

| Knock | Across | Along | What happened |
|---|---|---|---|
| Front left wheel into a lamp post, 19 mph | 1 g | 10 g | wing crushed 3.5 cm; wheel toed 1.3° |
| the same, 31 mph | 2 g | 25 g | wing 5.5 cm; toed 2.6° |
| the same, 43 mph | 2 g | 39 g | wing 2.9 cm; toed 0.5° |
| Sliding sideways into a 15 cm kerb, 9 mph | 1 g | 0 g | nothing |
| the same, 19 mph | 3 g | 4 g | nothing; rolled 6° |
| the same, 28 mph | 4 g | 2 g | it rolled over (97°) |
| Its side into a wall, 12 mph | 8 g | 1 g | nothing |
| the same, 25 mph | **24 g** | 1 g | **nothing**: the corner crushed 0.4 cm, the wheel toed 0.0° |

So a hard side hit right at the wheel does nothing to the wheel today. That's the gap.

### The proposal

- **Bent axle.** When a hub's sideways jolt passes a threshold (*guess*: 12 g), that wheel is toed in proportion (up to about 8°) and moved in by a few cm, through `set_wheel_geometry` as D-25 does. Camber is drawn on the page. It adds to D-25's crush toe, never undoes it. The car then pulls and scrubs, as D-25 measured.
- **Wheel off.** When the jolt passes a higher threshold (*guess*: 30 g), or the corner's crush panel is torn off along with a sideways jolt over the bend threshold:
  - The Jolt wheel is made to touch nothing: radius tiny, suspension zero.
  - A real wheel body is made at the hub, moving at the hub's speed and spinning as the wheel was. It rolls away, can hit zombies, and can be picked up with the wand.
  - The car drops onto a small hub piece at that corner that scrapes and sparks, as D-165's bare rim does.
  - By the side-wall measurements, about 25 mph bends and *guess* 31–37 mph knocks off. To be measured when built.
- **On the page.** The wheel's object is posed from the vehicle today. When it comes off, it becomes an ordinary body in the snapshot. A bent wheel is drawn at its new toe and camber. Both are woken for drawing (D-166).
- **Fixing.** The repair bay. By hand: question 5.
- **Not the beam jeeps.** They bend their own axles.

**Recommendation:** build both, bent axle first. 3–5 days.

---

## Questions for you

1. Soft-body cars: the outside crash view first, before the hybrid? (yes / no)
2. Bullets: real speeds (drop hardly shows in town) or slower rounds you can see fly? (real / slow)
3. Rounds ricochet only at shallow angles, as real ones do? (yes / no)
4. Sword: torso cuts (zombies in halves) in the first step? (yes / no)
5. A wheel knocked off: put back by hand (E held), or only at the repair bay? (hand / bay)
6. Can a loose rolling wheel kill a zombie? (yes / no)
