#!/bin/bash
# Every body in this directory, cut from its model by train/body.py (2026-10-27). The model
# files are not in the repo: MODELS is a directory holding each download unpacked under the
# name in the comments (see README.md for the sources), and the LibreQuake .blend files
# exported to .glb by `blender -b FILE --python train/blend2glb.py -- FILE.glb`.
set -e
cd "$(dirname "$0")/.."
MODELS=${MODELS:-$HOME/Desktop/gorymatter-models}
CUT="train/.venv/bin/python -I train/body.py"
LQ=$MODELS/librequake          # lq-NAME.glb beside the LibreQuake textures/NAME.mdl.0.png
GB=$MODELS/gamebanana          # the GameBanana archives, unpacked
OGA=$MODELS/opengameart        # the OpenGameArt archives, unpacked

# OpenGameArt, CC0
$CUT "$OGA/InfectedCityMan.fbx" --out bodies/city-zombie.gmbd --name city-zombie --texture "$OGA/Body1_BaseColor.png"
$CUT "$OGA/EvilCyborg/CyborgLowPoly.fbx" --out bodies/evil-cyborg.gmbd --name evil-cyborg --height 1.9

# Poly Pizza, CC0 (Quaternius's Skeleton, 2026-10-28; a six-bone rig: the torso, knees, elbows and feet cut by position)
$CUT "$MODELS/quaternius/skeleton.glb" --out bodies/skeleton.gmbd --name skeleton --mesh Skeleton --drop _end --map pelvis=Body --map thigh_l=Leg.L --map thigh_r=Leg.R

# LibreQuake, BSD-3 (facing +X in Blender's export but for the grunt; IK targets dropped)
$CUT "$LQ/lq-zombie.glb" --out bodies/lq-zombie.gmbd --name lq-zombie --forward=+x --drop IK --drop Torso_bot.00 --texture "$LQ/textures/zombie.mdl.0.png"

# GameBanana, each author's own terms (README.md); GoldSrc .mdl read directly, facing from the feet

# id Software's Quake shareware (the owner unpacked quake106.zip into ~/Desktop/gorymatter-models/quake/);
# the zombie and the palette read out of id1/pak0.pak with a pak reader; lab and demo only, never shipped
# (QUAKE holds progs/zombie.mdl and gfx/palette.lmp extracted from the pak)
$CUT "$QUAKE/progs/zombie.mdl" --out bodies/quake-zombie.gmbd --name quake-zombie --palette "$QUAKE/gfx/palette.lmp" --rest-frame 0
