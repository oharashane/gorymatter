"""Exports a .blend's armature and meshes to glTF for `train/body.py`, run inside Blender:

    blender -b model.blend --python train/blend2glb.py -- out.glb
    blender -b model.blend --python train/blend2glb.py -- out-anim.glb --anim

Everything in the file goes out with the armature, materials and the textures embedded. The
first form is the rest pose with no animation, for the cut. With `--anim` every action goes
out too, sampled at every frame of the scene's rate, so `train/anim.py` can retarget a
walk from it; the armature is left in its pose position for that, so the mesh in such a
file is not the one to cut from."""
import sys

import bpy

rest = sys.argv[sys.argv.index("--") + 1:]
out = rest[0]
anim = "--anim" in rest
for ob in bpy.data.objects:
    if ob.type == "ARMATURE":
        ob.data.pose_position = "POSE" if anim else "REST"
options = dict(
    filepath=out,
    export_format="GLB",
    export_image_format="AUTO",
    export_animations=anim,
    export_skins=True,
    export_apply=True,
    export_yup=True,
)
if anim:
    options.update(
        export_animation_mode="ACTIONS",
        export_force_sampling=True,
        export_frame_step=1,
        export_frame_range=False,
    )
bpy.ops.export_scene.gltf(**options)
print("wrote", out, "with animations" if anim else "")
