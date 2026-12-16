"""Blender: blender -b --python-exit-code 1 --python scripts/bake-bridge-sprites.py."""

import math
from pathlib import Path
from tempfile import TemporaryDirectory

import bpy
import numpy as np
from mathutils import Vector

ROOT = Path(__file__).resolve().parents[1]
MODELS = ROOT / "content/models/characters"
OUTPUT = ROOT / "content/bridge_test"
FRAME = 144
PITCH = math.atan(1 / math.sqrt(2))
YAW = math.radians(45)
CAMERA_SIZE = 4.7
CAMERA_TARGET_HEIGHT = 1.65
# Keep frame counts and direction order (+Z, +X, -Z, -X) in sync with bridge_test.rs.
CLIPS = (("Idle", 6), ("Running_A", 8))
ACTORS = (
    ("hero", "Knight", "Knight_", "1H_Melee_Attack_Slice_Horizontal"),
    ("skeleton", "Skeleton_Minion", "Skeleton_", "Unarmed_Melee_Attack_Punch_A"),
)


def aim(obj, point):
    obj.rotation_euler = (Vector(point) - obj.location).to_track_quat("-Z", "Y").to_euler()


def light(name, position, color, power, size):
    source = bpy.data.lights.new(name, "AREA")
    source.color = color
    source.energy = power
    source.shape = "DISK"
    source.size = size
    obj = bpy.data.objects.new(name, source)
    bpy.context.scene.collection.objects.link(obj)
    obj.location = position
    aim(obj, (0, 0, 1))


def stage():
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 12
    scene.cycles.use_denoising = True
    scene.render.resolution_x = FRAME
    scene.render.resolution_y = FRAME
    scene.render.resolution_percentage = 100
    scene.render.film_transparent = True
    scene.render.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform = "AgX"
    scene.world = bpy.data.worlds.new("Sky")
    scene.world.use_nodes = True
    background = scene.world.node_tree.nodes.get("Background")
    background.inputs["Color"].default_value = (0.50, 0.60, 0.75, 1)
    background.inputs["Strength"].default_value = 0.32

    camera = bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
    scene.collection.objects.link(camera)
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = CAMERA_SIZE
    target = Vector((0, 0, CAMERA_TARGET_HEIGHT))
    camera.location = target + 9 * Vector(
        (math.sin(YAW) * math.cos(PITCH), -math.cos(YAW) * math.cos(PITCH), math.sin(PITCH))
    )
    aim(camera, target)
    scene.camera = camera

    light("Warm key", (4, -4, 7), (1.0, 0.79, 0.59), 950, 4)
    light("Cool fill", (-3, -2, 4), (0.58, 0.73, 1.0), 350, 4)
    light("Rim", (-2, 4, 5), (1.0, 0.88, 0.72), 650, 3)


def tint(obj, color, hue=0.5):
    material = obj.data.materials[0].copy()
    obj.data.materials[0] = material
    nodes = material.node_tree.nodes
    links = material.node_tree.links
    base = next(node for node in nodes if node.type == "BSDF_PRINCIPLED").inputs["Base Color"]
    source = base.links[0].from_socket
    hsv = nodes.new("ShaderNodeHueSaturation")
    hsv.inputs["Hue"].default_value = hue
    links.new(source, hsv.inputs["Color"])
    mix = nodes.new("ShaderNodeMixRGB")
    mix.blend_type = "MULTIPLY"
    mix.inputs[0].default_value = 1.0
    mix.inputs[2].default_value = (*color, 1.0)
    links.new(hsv.outputs[0], mix.inputs[1])
    links.new(mix.outputs[0], base)


def bake(actor, model, body_prefix, attack):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(MODELS / f"{model}.glb"))
    rig = next(obj for obj in bpy.context.scene.objects if obj.type == "ARMATURE")
    for obj in bpy.context.scene.objects:
        if obj.type != "MESH":
            continue
        obj.hide_render = not (obj.name.startswith(body_prefix) or obj.name == "1H_Sword")
        if actor == "hero" and obj.name == "Knight_Cape":
            tint(obj, (0.95, 0.85, 0.60), hue=0.59)
        if actor == "skeleton" and obj.name in ("Skeleton_Minion_Cloak", "Skeleton_Minion_Body"):
            tint(obj, (0.63, 0.76, 0.87))

    pivot = bpy.data.objects.new("Facing", None)
    bpy.context.scene.collection.objects.link(pivot)
    rig.parent = pivot

    stage()
    scene = bpy.context.scene
    clips = (*CLIPS, (attack, 8))
    width = FRAME * sum(count for _, count in clips)
    height = FRAME * 4
    pixels = np.zeros((height, width, 4), dtype=np.float32)
    animation = rig.animation_data
    animation.use_nla = False
    with TemporaryDirectory(prefix="wildforge-sprite-") as directory:
        scene.render.filepath = str(Path(directory) / "frame.png")
        for direction in range(4):
            pivot.rotation_euler.z = direction * math.pi / 2
            column = 0
            for name, count in clips:
                animation.action = bpy.data.actions[name]
                animation.action_slot = animation.action.slots[0]
                start, end = animation.action.frame_range
                for index in range(count):
                    steps = count - 1 if name == attack else count
                    frame = start + (end - start) * index / steps
                    integer = math.floor(frame)
                    scene.frame_set(integer, subframe=frame - integer)
                    bpy.ops.render.render(write_still=True)
                    image = bpy.data.images.load(scene.render.filepath, check_existing=False)
                    data = np.empty(FRAME * FRAME * 4, dtype=np.float32)
                    image.pixels.foreach_get(data)
                    bpy.data.images.remove(image)
                    x = column * FRAME
                    y = (3 - direction) * FRAME
                    pixels[y:y + FRAME, x:x + FRAME] = data.reshape(FRAME, FRAME, 4)
                    column += 1

    pixels[pixels[:, :, 3] == 0] = 0
    atlas = bpy.data.images.new(actor, width, height, alpha=True)
    atlas.pixels.foreach_set(pixels.reshape(-1))
    atlas.filepath_raw = str(OUTPUT / f"{actor}.png")
    atlas.file_format = "PNG"
    atlas.save()


if __name__ == "__main__":
    OUTPUT.mkdir(parents=True, exist_ok=True)
    for spec in ACTORS:
        bake(*spec)
