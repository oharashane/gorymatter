# Bodies

A body file (`*.gmbd`, `humanoid::Spec`) is a humanoid cut into the lab's fourteen rigid
parts: each part's collision capsule (a box for a foot), its place in the bind pose, its
share of the mass, the anchor of its joint, and the piece of the model's mesh it carries,
flat shaded with a colour per face sampled from the model's texture. Every body stands in
the same bind pose (along +Y, facing +Z, arms out along ±X, pelvis origin at the hips) with
the same joints, ranges and muscles, so every clip in `clips/` plays on every body and a
policy is trained per body on the same recipe. `train/body.py` makes them from a rigged
model (glTF, or binary FBX through its own reader); the capsule man is built in and has no
file. The bodies here are the first set the owner asked for on 2026-10-27: a few humans in
the look of Half-Life, Counter-Strike and the old Grand Theft Autos, a few zombies, a robot.

```text
gmbd 1 name NAME mass KG pelvis_height M
part ROLE capsule HALF_HEIGHT RADIUS | box HX HY HZ  centre X Y Z  joint X Y Z  mass FRACTION  colour C  vertices NV faces NF
v X Y Z R G B      (NV lines, the part's own frame, metres and 0..255)
f A B C            (NF lines)
```

| body | model | author, licence | height, mass | faces | cut with |
|---|---|---|---|---|---|
| `ps2-man` | PS2 Styled Characters, male mesh | Wobble Blocks, CC0 | 1.80 m, 80 kg | 1,880 | `--mesh Masc` |
| `ps2-woman` | PS2 Styled Characters, female mesh | Wobble Blocks, CC0 | 1.70 m, 67 kg | 2,136 | `--mesh Femme --height 1.7` |
| `ww2-soldier` | Rigged Lowpoly WW2 Soldier | nisu, CC0 | 1.80 m, 80 kg | 5,075 | |
| `quat-human` | Animated Human | Quaternius, CC0 | 1.80 m, 80 kg | 1,578 | `--forward +x --texture ClothedLightSkin.png` |
| `xcvg-person` | Rigged and Animated Humanoid | XCVG, CC0 | 1.80 m, 80 kg | 896 | |
| `city-zombie` | Male City Zombie | Rikindle3D, CC0 | 1.80 m, 80 kg | 24,046 | `--texture Body1_BaseColor.png` (the file has one material for skin and clothes; the skin texture on everything gives the flayed look) |
| `kenney-zombie` | Animated Characters: Retro, `zombieMaleA` skin | Kenney, CC0 | 1.80 m, 80 kg | 1,604 | `--texture zombieMaleA.png` |
| `kenney-cyborg` | Animated Characters: Protagonists, `cyborgFemaleA` skin | Kenney, CC0 | 1.80 m, 80 kg | 1,604 | `--texture cyborgFemaleA.png` |

Sources: the OpenGameArt pages of each (PS2 Styled Characters `ps2characterbase_0.zip`,
`lowpolysoldier.zip`, `Animated Human by @Quaternius_0.zip`, `animated humanoid.zip`,
`Male City Zombie.7z`) and kenney.nl's Animated Characters packs. CC0 asks nothing; the
authors are named here as a courtesy. Mass is 80 kg at 1.80 m, scaled by the cube of the
height. The model files themselves are not in the repo; the body files are what the lab
reads.

Not yet cut, for want of a converter: LibreQuake's zombie (the Quake zombie remake,
BSD-3) and the PSX skeleton (CC-BY 4.0) ship as `.blend` only, and the Evil Cyborg (CC0)
as ASCII FBX 6.1, which `train/body.py` does not read yet.
