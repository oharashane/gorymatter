# Bodies

A body file (`*.gmbd`, `humanoid::Spec`) is a humanoid cut into the lab's fourteen rigid
parts: each part's collision capsule (a box for a foot), its place in the bind pose, its
share of the mass, the anchor of its joint, and the piece of the model's mesh it carries,
flat shaded with a colour per face sampled from the model's texture. Every body stands in
the same bind pose (along +Y, facing +Z, arms out along ±X, pelvis origin at the hips) with
the same joints, ranges and muscles, so every clip in `clips/` plays on every body and a
policy is trained per body on the same recipe. `train/body.py` makes them from a rigged
model (glTF, FBX or a GoldSrc `.mdl` through its own readers; a `.blend` goes through
Blender and `train/blend2glb.py` first); the capsule man is built in and has no file. The bodies here are the three the owner kept from the first set (2026-10-27): two zombies
and a cyborg; the rest of that set is recorded below.

```text
gmbd 1 name NAME mass KG pelvis_height M
part ROLE capsule HALF_HEIGHT RADIUS | box HX HY HZ  centre X Y Z  joint X Y Z  mass FRACTION  colour C  [strength S]  vertices NV faces NF
v X Y Z R G B      (NV lines, the part's own frame, metres and 0..255)
f A B C            (NF lines)
```

| body | model | author, licence | height, mass | faces | cut with |
|---|---|---|---|---|---|
| `city-zombie` | Male City Zombie | Rikindle3D, CC0 | 1.80 m, 80 kg | 24,046 | `--texture Body1_BaseColor.png` (the file has one material for skin and clothes; the skin texture on everything gives the flayed look) |
| `city-zombie-strong` | the city zombie's file with stronger muscles (`strength`: arms 1.6, forearms 1.8, abdomen and chest 1.25), its own body so the city zombie's policies stay as they are | as `city-zombie` | 1.80 m, 80 kg | 24,046 | copied from `city-zombie.gmbd` (2026-10-28, the owner: "let's try a stronger zombie model as a new model so we can still keep some the existing stuff") |
| `evil-cyborg` | Evil Cyborg, `CyborgLowPoly.fbx` (ASCII FBX 6.1) | Irondust, CC0 | 1.90 m, 94 kg | 2,062 | `--height 1.9` |
| `lq-zombie` | LibreQuake `zombie.mdl.blend`, exported to glTF by `train/blend2glb.py` | LibreQuake contributors, BSD-3 | 1.80 m, 80 kg | 426 | `--forward=+x --drop IK --drop Torso_bot.00 --texture zombie.mdl.0.png` |
| `quake-zombie` | Quake's own `progs/zombie.mdl` (1996), read from the shareware's `pak0.pak` by `train/body.py` itself | id Software, the shareware licence: **for the lab and the demo only, never shipped** | 1.80 m, 80 kg | 347 | `--palette gfx/palette.lmp --rest-frame 0` (the stand's first frame) |

The black robots (D-183, 2026-11-15): one skeleton, three looks, made by `train/trooper.py`
(`--look cyborg|skeleton|bones`), no model cut. Every look has the same parts, shapes, joints and
masses, so the one controller walk (`lab::march`) fits them all: 200 kg, the pelvis 1.02 m over
the soles (legs 0.47 + 0.47 m), the head's top about 2.0 m, plated feet 26 by 15 cm, and a machine's
joints in the header (`ankle_up 0.65 hip_back 0.45`: the ankle bends 37 degrees toes up, the hip
26 back; `humanoid::Spec`). An unlit eye is the colour (14, 6, 6) on the head, which the game finds
and lays its glow over.

| body | look | made from | faces |
|---|---|---|---|
| `trooper-cyborg` | the evil cyborg's mesh refitted onto the robots' skeleton, toned black and gunmetal, its eyes set down in the sockets under its brow (the owner, 2026-11-16: "the red eyes need to be lowered to fit into the eye sockets right under them"): the owner's pick ("the first robot candidate is good, i like the shiny metallic look") | `evil-cyborg.gmbd` (Evil Cyborg, Irondust, CC0) | 2,086 |
| `trooper` | a mechanical skeleton: a faceted helmet-skull with an eye slit, an open ribcage of bars, rods and pistons | primitives, original | 3,126 |
| `trooper-bones` | an anatomical metal skeleton: a skull with its orbits and nose cut through, thin bones, seven rib pairs, long fingers | primitives, original | 7,454 |
| `trooper-enforcer` | Irondust's "Sci-fi soldier" refitted onto the robots' skeleton in black metal, two eye sockets added: the enforcer, the second type of A's style (the owner on it, look D: "robot d is pretty good too and close enough to robot a that they could be two types of the same style") | Sci-fi soldier (`Sci-fi Soldiers 2/Mesh.fbx`, Irondust, CC0; `~/gorymatter-data/models/irondust-scifi-soldier`), cut by `train/body.py Mesh.fbx --out soldier.gmbd --name soldier --height 1.9`, refitted in black metal by `train/trooper.py --model soldier.gmbd --black --eyes --out bodies/trooper-enforcer.gmbd` | 4,550 |
| `trooper-manny` | look G: a realistic human skeleton in black metal, eyes deep in its skull's orbits (the more realistic, creepier skeleton the owner asked for on look C: "it needs to be a bit more realistic and creepy looking") | "Simple Rigged Skeleton" ("Manny", Gord Goodwin, CC0; `~/gorymatter-data/models/skeleton/fgc_skeleton.glb`), cut by `train/body.py fgc_skeleton.glb --out manny.gmbd --name manny --height 1.9 --drop MCH --drop CONTROL --map forearm_l=RADIUS.L`, refitted by `train/trooper.py --model manny.gmbd --black --skull --out bodies/trooper-manny.gmbd`: its lumbar spine stretched to the robots' shoulders, its ribcage squeezed to 0.7 of its height and centred on the robots' chest (the owner, 2026-11-16: "rib cage way too long"), its arm mapped from its own elbow and hand's end (the cut's forearm joint sits at the wrist; stretched from there its "fingers are way too long"), each leg moved across onto the robots' upright legs and the feet under the ankles ("the ankles don't align with the feet") | 15,657 |

The witch (D-213, 2026-12-02, the owner: "i want a blair witch vibe"): the black robots' skeleton
and collision shapes (`trooper.PARTS`, so `lab::march` walks her) at 60 kg, drawn from primitives by
`train/witch.py`, which holds every part of her look (`LOOKS`, `--look`); the game reads only the
file, so a look is swapped by writing another (`PLAY_WITCH_BODY` loads one). First tries for the
owner to pick from, the first in the game:

| body | look | made from | faces |
|---|---|---|---|
| `witch` | `hood`: a deep hood over a shadowed face with two dull eyes, a long ragged robe to the shins, bare grey hands with long fingers | primitives, original | 1,715 |
| (not kept) | `veil`: a torn veil over a pale face, long grey hair, a shawl (`--look veil`) | primitives, original | 1,468 |
| (not kept) | `bark`: bound in strips like a stick figure, a hood of sacking, red eyes (`--look bark`) | primitives, original | 1,987 |

The players' body (D-27, 2026-11-01, the owner: "bodies for other players and for your own
body yes"): `lq-player.gmbd`, the LibreQuake Ranger (BSD-3), cut 2026-10-27 and dropped as
a walker then (see below), brought back from the history unchanged as a human, not a
zombie, for the game to pose by hand from the clips (no policy, no physics while alive).

Cut bodies (2026-10-29, the owner: crawling "with one leg, and with no legs, or with one
arm or no arms ... giving them goals and parameters ... and just see what it comes up
with"): a two-line file names a base body and the parts cut off it (`gmbd-cut 1 base FILE
without PART ...`, `humanoid::Spec::cut`), so no mesh is copied. The cut parts stay in the
skeleton with 1% of their mass and muscle, touch nothing and are not drawn; the stump is
the open end of the part above.

| body | base | cut off |
|---|---|---|
| `city-zombie-one-leg` | `city-zombie` | the left leg at the hip |
| `city-zombie-no-legs` | `city-zombie` | both legs at the hip |
| `city-zombie-one-arm` | `city-zombie` | the right arm at the shoulder |
| `city-zombie-no-arms` | `city-zombie` | both arms at the shoulder |

The Quake model is the owner's comparison piece (2026-10-27, "i want to see the actual
quake zombie model and animation, even if we're never use it"). A Quake `.mdl` has no
skeleton, every frame is the mesh again, so `train/idpo.py` sorts the rest frame's 177
vertices into the fourteen parts by height and reach, lets the animation settle the
doubtful ones (a hanging hand and an outer thigh sit at the same reach; the part whose rigid
motion over the 198 frames explains a vertex best takes it), fits each part from the rings
of vertices at its joints (this mesh's shins are a knee ring and an ankle ring with nothing
between), and gives each face to the part whose motion explains its corners. Its walk and
run are fitted the same way into `clips/` (`clips/README.md`).

Sources: the OpenGameArt pages of each (PS2 Styled Characters `ps2characterbase_0.zip`,
`lowpolysoldier.zip`, `Animated Human by @Quaternius_0.zip`, `animated humanoid.zip`,
`Male City Zombie.7z`, `Evil Cyborg`), LibreQuake's repository (`lq1/progs/src/`, the
`.blend` sources and `textures/`), and GameBanana's Half-Life and Counter-Strike 1.6 player
model pages (the `.mdl` files, read by `train/body.py` itself). CC0 asks nothing and the
authors are named as a courtesy; BSD-3 asks for the notice; the GameBanana models carry
their authors' own terms, quoted above, and GameBanana's default for a page with none is
CC BY-NC-ND 4.0, so a body from there is for the lab and the private demo until its author
is asked, and none ships in a game. Mass is 80 kg at 1.80 m, scaled by the cube of the
height. The model files themselves are not in the repo; the body files are what the lab
reads.

Dropped on the owner's word on the evening of 2026-10-27, having watched them all walk: "i
like the two zombies (city and lq) and the evil cyborg ... i don't really like any of the
other models". Their cuts, for the record (the body files and their walkers are in the
history, the exact commands were in `cuts.sh`); the Half-Life, Counter-Strike and PS1
`.mdl` bodies showed their textures on the inside, which he noticed. That was the face
winding: Quake and GoldSrc wind their triangles clockwise seen from outside (the engines
cull front faces), the lab and the page take counter-clockwise as outward, and both
loaders now reverse each face's corners (found again on the Quake zombie, 2026-10-27;
checked by the share of faces whose normal points away from the part's centre, 0.0 to 0.4
before, 0.6 to 1.0 after, as the glTF and FBX cuts read):

| body | model | author, licence | height, mass | faces | cut with |
|---|---|---|---|---|---|
| `ps2-man` | PS2 Styled Characters, male mesh | Wobble Blocks, CC0 | 1.80 m, 80 kg | 1,880 | `--mesh Masc` |
| `ps2-woman` | PS2 Styled Characters, female mesh | Wobble Blocks, CC0 | 1.70 m, 67 kg | 2,136 | `--mesh Femme --height 1.7` |
| `ww2-soldier` | Rigged Lowpoly WW2 Soldier | nisu, CC0 | 1.80 m, 80 kg | 5,075 | |
| `quat-human` | Animated Human | Quaternius, CC0 | 1.80 m, 80 kg | 1,578 | `--forward +x --texture ClothedLightSkin.png` |
| `xcvg-person` | Rigged and Animated Humanoid | XCVG, CC0 | 1.80 m, 80 kg | 896 | |
| `hl-eric` | "[Feb 2000] Eric", a Half-Life deathmatch player model | Eric Testroete, no licence stated | 1.80 m, 80 kg | 632 | |
| `cs-mercenary` | Elite mercenary, a Counter-Strike 1.6 player model | nexomul, non-commercial with credit | 1.80 m, 80 kg | 3,612 | |
| `psx-alien` | PS1 Low Poly Grey Alien, a Half-Life player model | Jellypack and Kyle WoodenMan, CC BY-NC 4.0 | 1.80 m, 80 kg | 692 | |
| `lq-player` | LibreQuake `player.mdl.blend` (Ranger) | LibreQuake contributors, BSD-3 | 1.80 m, 80 kg | 840 | `--forward=+x --map pelvis=base --map forearm_l=L.arm --map forearm_r=R.arm --drop gun --drop axe --drop flash` |
| `lq-soldier` | LibreQuake `soldier.mdl.blend` (the grunt) | LibreQuake contributors, BSD-3 | 1.80 m, 80 kg | 684 | `--forward=-x`, every bone by `--map` (the rig's are `Bone.N`), the gun's `Bone.004`/`Bone.005` dropped |
| `lq-enforcer` | LibreQuake `enforcer.mdl.blend` | LibreQuake contributors, BSD-3 | 1.80 m, 80 kg | 342 | `--forward=+x --drop ik --drop pull --drop weapon --drop tube --drop muzzle` |
| `lq-knight` | LibreQuake `knight.mdl.blend` (sword in hand, part of the mesh) | LibreQuake contributors, BSD-3 | 1.80 m, 80 kg | 511 | `--forward=+x`, the spine, arm and leg chains by `--map` |
| `lq-hknight` | LibreQuake `hknight.mdl.blend` (the hell knight) | LibreQuake contributors, BSD-3 | 2.10 m, 127 kg | 374 | `--forward=+x --height 2.1`, chains by `--map`, `Wep` dropped |
| `lq-ogre` | LibreQuake `ogre.mdl.blend` (chainsaw dropped) | LibreQuake contributors, BSD-3 | 1.80 m, 80 kg | 392 | `--forward=+x --drop ik --drop "t " --drop drill --drop base` |

Cut and dropped on 2026-10-28, unseen in motion: Quaternius's CC0 Skeleton from Poly Pizza
(a six-bone cartoon, `--mesh Skeleton --drop _end --map pelvis=Body --map thigh_l=Leg.L
--map thigh_r=Leg.R`), "not the right skeleton for this game, it needs to be more realistic
looking" on seeing its preview.

Not cut, or cut and dropped earlier that day: Kenney's figures and the
bunnygirl; not cut: the chibi packs, the
GameBanana models rebuilt from Valve's own meshes (`hev-mk3`, `bringus`, `puffpuff`, the
Ivan recreation, every GTA character), the Demon Merc (its mesh reaches 230 units past its
body somewhere; not looked into), Dr. Doe and the water-cooler robot (off the brief). The
LibreQuake `.blend` files were exported by the owner (`blender -b FILE --python
train/blend2glb.py -- FILE.glb`, Blender 4.5) and cut from the glTF; every cut's exact
command is in `bodies/cuts.sh`. A rig whose bone names place nothing (the grunt's are
`Bone.N`) gets its bones listed by height when the cut stops for want of a hips bone, which
is what the `--map` lists were written from.

`strength S` on a part line scales the torque of the joint that part hangs from (1 when
left out): the muscle table in `humanoid::muscle` is one human's, and a body can be a
stronger one without a table of its own.
