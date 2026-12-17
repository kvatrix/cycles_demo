"""Blender host for the installed CS2 Asset Manager. One isolated bake process.
Arguments: JSON job (item, kit, src, pak, cache, variants[{dir,rel,seed,wear}]).
"""
import bpy, json, pathlib, sys
job=json.loads(pathlib.Path(sys.argv[-1]).read_bytes())
bpy.ops.wm.read_factory_settings(use_empty=True)
for directory in bpy.utils.script_paths(subdir="addons"):
    if directory not in sys.path:sys.path.append(directory)
from CS2_ASSET_MANAGER_FULL import cs2_skins as skins
if not hasattr(bpy.types.Object,"cs2_skin_wear"):skins.register()
skins.anim.game_vpk_path=lambda:job["pak"]
def cache(*parts):
    p=pathlib.Path(job["cache"]).joinpath(*parts);p.mkdir(parents=True,exist_ok=True);return str(p)
skins.cache_dir=cache
bpy.ops.import_scene.gltf(filepath=job["src"])
rig=next(o for o in bpy.context.scene.objects if o.type=="ARMATURE")
rig[skins.MODEL_KEY]=job["item"]
info,_=skins.apply_skin(rig,job["kit"])
mat=skins.skin_material(rig)
if mat is None:raise ValueError("Paint kit did not bind to the model")
mat.name="surface"
targets=[o for o in bpy.context.scene.objects if o.type=="MESH" and not o.hide_render and any(s.material==mat for s in o.material_slots)]
if not targets:raise ValueError("No visible paintable mesh")
bpy.ops.object.select_all(action="DESELECT")
for ob in targets:ob.select_set(True)
bpy.context.view_layer.objects.active=targets[0]
scene=bpy.context.scene;scene.render.engine="CYCLES";scene.cycles.samples=2;scene.cycles.device="CPU"
for v in job["variants"]:
    dest=pathlib.Path(v["dir"]);dest.mkdir(parents=True,exist_ok=True)
    if not info["wear_min"]-1e-7<=v["wear"]<=info["wear_max"]+1e-7 or not 0<=v["seed"]<=1000:raise ValueError("Seed or wear out of range")
    rig.cs2_skin_seed=v["seed"];rig.cs2_skin_wear=max(info["wear_min"],min(info["wear_max"],v["wear"]));skins.update_skin(rig)
    baked=skins.bake_skin_material(mat,1024,str(dest))
    if baked is None:raise ValueError("Could not bake surface")
    bpy.data.materials.remove(baked)
    rel=v["rel"]
    (dest/"finish.vmat").write_text('Layer0\n{\n shader "csgo_complex.vfx"\n'+''.join(
        f' {prop} "{rel}/surface_{channel}.png"\n' for prop,channel in
        (("TextureColor","color"),("TextureRoughness","roughness"),("TextureMetalness","metallic")))+'}\n',encoding="ascii")
