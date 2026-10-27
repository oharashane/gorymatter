"""Exports a .blend's armature and meshes to glTF for `train/body.py`, run inside Blender:

    blender -b model.blend --python train/blend2glb.py -- out.glb

Everything in the file goes out in its rest pose with the armature, materials and the
textures embedded; no animation (the clips are the lab's own)."""
import sys

import bpy

out = sys.argv[sys.argv.index("--") + 1]
for ob in bpy.data.objects:
    if ob.type == "ARMATURE":
        ob.data.pose_position = "REST"
bpy.ops.export_scene.gltf(
    filepath=out,
    export_format="GLB",
    export_image_format="AUTO",
    export_animations=False,
    export_skins=True,
    export_apply=True,
    export_yup=True,
)
print("wrote", out)
