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
$CUT "$OGA/PS2CharacterBase.fbx" --out bodies/ps2-man.gmbd --name ps2-man --mesh Masc
$CUT "$OGA/PS2CharacterBase.fbx" --out bodies/ps2-woman.gmbd --name ps2-woman --mesh Femme --height 1.7
$CUT "$OGA/LowpolySoldier/LowpolySoldier.fbx" --out bodies/ww2-soldier.gmbd --name ww2-soldier
$CUT "$OGA/Animated Human by @Quaternius/FBX/Animated Human.fbx" --out bodies/quat-human.gmbd --name quat-human --forward +x --texture "$OGA/Animated Human by @Quaternius/ClothedLightSkin.png"
$CUT "$OGA/person_animated.fbx" --out bodies/xcvg-person.gmbd --name xcvg-person
$CUT "$OGA/InfectedCityMan.fbx" --out bodies/city-zombie.gmbd --name city-zombie --texture "$OGA/Body1_BaseColor.png"
$CUT "$OGA/EvilCyborg/CyborgLowPoly.fbx" --out bodies/evil-cyborg.gmbd --name evil-cyborg --height 1.9

# LibreQuake, BSD-3 (facing +X in Blender's export but for the grunt; IK targets dropped)
$CUT "$LQ/lq-zombie.glb" --out bodies/lq-zombie.gmbd --name lq-zombie --forward=+x --drop IK --drop Torso_bot.00 --texture "$LQ/textures/zombie.mdl.0.png"
$CUT "$LQ/lq-player.glb" --out bodies/lq-player.gmbd --name lq-player --forward=+x --map pelvis=base --map forearm_l=L.arm --map forearm_r=R.arm --drop gun --drop axe --drop flash --texture "$LQ/textures/player.mdl.0.png"
$CUT "$LQ/lq-soldier.glb" --out bodies/lq-soldier.gmbd --name lq-soldier --forward=-x --drop IK --drop Bone.004 --drop Bone.005 --drop Plane \
  --map pelvis=Bone --map pelvis=Bone.001 --map pelvis=Leg.L.001 --map pelvis=Leg.R.001 --map abdomen=Bone.002 --map chest=Bone.003 --map chest=Bone.007 --map chest=Bone.008 --map head=Bone.006 \
  --map upper_arm_l=Arm.L.002 --map upper_arm_r=Arm.R.002 --map forearm_l=Arm.L.005 --map forearm_r=Arm.R.005 --map forearm_l=Arm.L.006 --map forearm_r=Arm.R.006 \
  --map thigh_l=Leg.L.002 --map thigh_r=Leg.R.002 --map shin_l=Leg.L.003 --map shin_r=Leg.R.003 --map foot_l=Leg.L.004 --map foot_r=Leg.R.004 --texture "$LQ/textures/soldier.mdl.0.png"
$CUT "$LQ/lq-enforcer.glb" --out bodies/lq-enforcer.gmbd --name lq-enforcer --forward=+x --drop ik --drop pull --drop weapon --drop tube --drop muzzle --texture "$LQ/textures/enforcer.mdl.0.png"
$CUT "$LQ/lq-knight.glb" --out bodies/lq-knight.gmbd --name lq-knight --forward=+x --drop IK --drop carsosan \
  --map pelvis=Spine.008 --map pelvis=Spine.001 --map abdomen=Spine.002 --map chest=Spine.003 --map chest=Spine.004 --map chest=Spine.005 --map chest=Spine.006 --map head=Spine.007 --map chest=Arm.L.001 --map chest=Arm.R.001 \
  --map upper_arm_l=Arm.L.002 --map upper_arm_r=Arm.R.002 --map forearm_l=Arm.L.003 --map forearm_r=Arm.R.003 --map forearm_l=Arm.L.004 --map forearm_r=Arm.R.004 \
  --map thigh_l=Leg.L.001 --map thigh_r=Leg.R.001 --map shin_l=Leg.L.002 --map shin_r=Leg.R.002 --map foot_l=Leg.L.003 --map foot_r=Leg.R.003 --map foot_l=Leg.L.004 --map foot_r=Leg.R.004 --map foot_l=Leg.L.005 --map foot_r=Leg.R.005 --texture "$LQ/textures/knight.mdl.0.png"
$CUT "$LQ/lq-hknight.glb" --out bodies/lq-hknight.gmbd --name lq-hknight --forward=+x --height 2.1 --drop IK --drop Wep --drop biohell --drop All.000 --drop Spine.009 \
  --map pelvis=Spine.000 --map pelvis=Loincloth.000 --map pelvis=Loincloth.001 --map abdomen=Spine.001 --map chest=Spine.002 --map head=Spine.004 --map chest=Arm.L.001 --map chest=Arm.R.001 \
  --map upper_arm_l=Arm.L.002 --map upper_arm_r=Arm.R.002 --map forearm_l=Arm.L.003 --map forearm_r=Arm.R.003 --map forearm_l=Arm.L.004 --map forearm_r=Arm.R.004 --map forearm_l=Arm.L.005 --map forearm_r=Arm.R.005 --map forearm_l=Arm.L.006 --map forearm_r=Arm.R.006 --map forearm_l=Arm.L.007 --map forearm_r=Arm.R.007 \
  --map thigh_l=Leg.L.001 --map thigh_r=Leg.R.001 --map shin_l=Leg.L.002 --map shin_r=Leg.R.002 --map foot_l=Leg.L.003 --map foot_r=Leg.R.003 --map foot_l=Leg.L.004 --map foot_r=Leg.R.004 --map foot_l=Leg.L.005 --map foot_r=Leg.R.005 --texture "$LQ/textures/hknight.mdl.0.png"
$CUT "$LQ/lq-ogre.glb" --out bodies/lq-ogre.gmbd --name lq-ogre --forward=+x --drop ik --drop "t " --drop drill --drop base --texture "$LQ/textures/ogre.mdl.0.png"

# GameBanana, each author's own terms (README.md); GoldSrc .mdl read directly, facing from the feet
$CUT "$GB/eric-2000/eric.mdl" --out bodies/hl-eric.gmbd --name hl-eric
$CUT "$GB/cs16-elite-mercenary-nexomul/Elite mercenary(nexomul)/guerilla/guerilla.mdl" --out bodies/cs-mercenary.gmbd --name cs-mercenary
$CUT "$GB/psx-grey-alien/valve/player/alien/alien.mdl" --out bodies/psx-alien.gmbd --name psx-alien
$CUT "$GB/bunnygirl-felinight/traditional_bunnygirl_forHL/valve/models/player/tbunnygirl_v2/tbunnygirl_v2.mdl" --out bodies/hl-bunnygirl.gmbd --name hl-bunnygirl --height 1.7
