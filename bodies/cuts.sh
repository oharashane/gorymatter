#!/bin/bash
# Every body in this directory, cut from its model by train/body.py (2026-10-27). The model
# files are not in the repo: MODELS is a directory holding each download unpacked under the
# name in the comments (see README.md for the sources), and the LibreQuake .blend files
# exported to .glb by `blender -b FILE --python train/blend2glb.py -- FILE.glb`.
set -e
cd "$(dirname "$0")/.."
MODELS=${MODELS:-$HOME/gorymatter-data/models}
CUT="train/.venv/bin/python -I train/body.py"
LQ=$MODELS/librequake          # lq-NAME.glb beside the LibreQuake textures/NAME.mdl.0.png
GB=$MODELS/gamebanana          # the GameBanana archives, unpacked
OGA=$MODELS/opengameart        # the OpenGameArt archives, unpacked

# OpenGameArt, CC0
$CUT "$OGA/InfectedCityMan.fbx" --out bodies/city-zombie.gmbd --name city-zombie --texture "$OGA/Body1_BaseColor.png"
$CUT "$OGA/EvilCyborg/CyborgLowPoly.fbx" --out bodies/evil-cyborg.gmbd --name evil-cyborg --height 1.9

# LibreQuake, BSD-3 (facing +X in Blender's export but for the grunt; IK targets dropped)
$CUT "$LQ/lq-zombie.glb" --out bodies/lq-zombie.gmbd --name lq-zombie --forward=+x --drop IK --drop Torso_bot.00 --texture "$LQ/textures/zombie.mdl.0.png"

# GameBanana, each author's own terms (README.md); GoldSrc .mdl read directly, facing from the feet

# (the Quake shareware zombie's cut was removed with its body before the repo went public, 2026-12-06)
