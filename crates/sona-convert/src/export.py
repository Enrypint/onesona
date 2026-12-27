# Runs inside of Blender: writes the open file as model.fbx, its textures, and notes.json with what FBX cannot say.
import functools
import json
import os
import shutil
import sys

import bpy

out = sys.argv[sys.argv.index('--') + 1]
layer = bpy.context.view_layer
SKIPPED = {'Normal', 'Roughness', 'Metallic', 'Alpha', 'Fac', 'Factor', 'Vector', 'Strength', 'IOR', 'Weight', 'Specular'}
FIRST = ['Base Color', 'Color', 'Emission Color', 'Emission']


def is_skinned(ob):
    return any(m.type == 'ARMATURE' and m.object for m in ob.modifiers) or bool(ob.parent and ob.parent.type == 'ARMATURE')


def reached(socket, seen):
    """The first picture that leads into a socket."""
    for link in socket.links:
        node = link.from_node
        if (node.name, id(node.id_data)) in seen:
            continue
        seen.add((node.name, id(node.id_data)))
        if node.type == 'TEX_IMAGE':
            if node.image:
                return node.image
            continue
        inputs = list(node.inputs)
        if node.type == 'GROUP' and node.node_tree:
            ends = [n for n in node.node_tree.nodes if n.type == 'GROUP_OUTPUT']
            inputs = [s for n in ends for s in n.inputs if s.name == link.from_socket.name] + inputs
        inputs.sort(key=lambda s: FIRST.index(s.name) if s.name in FIRST else len(FIRST))
        for inner in inputs:
            image = inner.name not in SKIPPED and reached(inner, seen)
            if image:
                return image
    return None


@functools.cache
def saved(image):
    """The name of a copy of the picture beside the model, or only its name if its file is gone."""
    if not image:
        return None
    path = bpy.path.abspath(image.filepath, library=image.library)
    name = os.path.basename(path.replace('\\', '/')) or image.name
    if image.packed_file:
        copy = f'{len(os.listdir(out))} {name}'
        with open(os.path.join(out, copy), 'wb') as file:
            file.write(image.packed_file.data)
    elif os.path.isfile(path):
        copy = f'{len(os.listdir(out))} {name}'
        shutil.copyfile(path, os.path.join(out, copy))
    elif image.has_data:
        copy = f'{len(os.listdir(out))} {image.name}.png'
        image.file_format = 'PNG'
        image.save(filepath=os.path.join(out, copy))
    else:
        return {'missing': name}
    return {'file': copy}


def describe(material):
    notes = {'color': list(material.diffuse_color), 'double': not material.use_backface_culling, 'alpha': False}
    ends = [n for n in material.node_tree.nodes if n.type == 'OUTPUT_MATERIAL'] if material.node_tree else []
    if not ends:
        return notes
    end = next((n for n in ends if n.is_active_output), ends[0])
    notes['texture'] = saved(reached(end.inputs['Surface'], set()))
    nodes = [n for n in material.node_tree.nodes if n.outputs and any(s.is_linked for s in n.outputs)]
    notes['alpha'] = any(n.type == 'BSDF_TRANSPARENT' for n in nodes)
    main = next((n for n in nodes if n.type == 'BSDF_PRINCIPLED'), None)
    plain = next((n for n in nodes if n.type != 'BSDF_TRANSPARENT' and 'Color' in n.inputs and n.outputs[0].type == 'SHADER'), None)
    if main:
        find = lambda *names: next((main.inputs[name] for name in names if name in main.inputs), None)
        color, alpha, glow, strength = find('Base Color'), find('Alpha'), find('Emission Color', 'Emission'), find('Emission Strength')
        notes['color'] = list(color.default_value)[:3] + [1 if alpha.is_linked else alpha.default_value]
        notes['alpha'] |= alpha.is_linked or alpha.default_value < 1
        if glow and strength and (strength.is_linked or strength.default_value > 0):
            notes['glow'] = [c * (1 if strength.is_linked else strength.default_value) for c in list(glow.default_value)[:3]]
            notes['glow_texture'] = saved(reached(glow, set()))
            if notes['glow_texture']:
                notes['glow'] = [1, 1, 1]
                if notes['glow_texture'] == notes['texture']:
                    # All that is seen is light.
                    notes['texture'] = None
        normal = find('Normal')
        bump = normal.links[0].from_node if normal and normal.is_linked else None
        if bump and bump.type == 'NORMAL_MAP':
            notes['normal_texture'] = saved(reached(bump.inputs['Color'], set()))
    elif plain and not plain.inputs['Color'].is_linked:
        notes['color'] = list(plain.inputs['Color'].default_value)
    return notes


def flatten(ob):
    """Applies modifiers to a mesh and to every one of its blend shapes, which Blender itself refuses to do."""
    skins = [m for m in ob.modifiers if m.type == 'ARMATURE']
    was = [m.show_viewport for m in skins]
    for m in skins:
        m.show_viewport = False
    keys = [key.name for key in ob.data.shape_keys.key_blocks]
    ob.show_only_shape_key = True
    shapes, basis = [], None
    for i in range(len(keys)):
        ob.active_shape_key_index = i
        layer.update()
        done = ob.evaluated_get(bpy.context.evaluated_depsgraph_get())
        mesh = bpy.data.meshes.new_from_object(done, preserve_all_data_layers=True, depsgraph=bpy.context.evaluated_depsgraph_get())
        points = [0.0] * (len(mesh.vertices) * 3)
        mesh.vertices.foreach_get('co', points)
        shapes.append(points)
        if basis is None:
            basis = mesh
        else:
            bpy.data.meshes.remove(mesh)
    if all(len(points) == len(shapes[0]) for points in shapes):
        ob.shape_key_clear()
        ob.data = basis
        for name, points in zip(keys, shapes):
            ob.shape_key_add(name=name, from_mix=False).data.foreach_set('co', points)
    for m in [m for m in ob.modifiers if m.type != 'ARMATURE']:
        ob.modifiers.remove(m)
    ob.show_only_shape_key = False
    for m, shown in zip(skins, was):
        m.show_viewport = shown


if bpy.context.object and bpy.context.object.mode != 'OBJECT':
    bpy.ops.object.mode_set(mode='OBJECT')
handles = {bone.custom_shape for ob in layer.objects if ob.type == 'ARMATURE' for bone in ob.pose.bones if bone.custom_shape}
hidden = []
for ob in list(layer.objects):
    is_hidden = ob.hide_viewport or not ob.visible_get()
    is_model = ob.type in {'MESH', 'CURVE', 'SURFACE', 'FONT', 'META', 'ARMATURE', 'EMPTY'} and ob not in handles
    if not is_model or (is_hidden and ob.type != 'ARMATURE' and not is_skinned(ob)) or (ob.type == 'MESH' and ob.display_type in {'WIRE', 'BOUNDS'}):
        bpy.data.objects.remove(ob)
        continue
    if is_hidden and ob.type != 'ARMATURE':
        hidden.append(ob.name)
    ob.hide_viewport = False
    ob.hide_set(False)
    if ob.type == 'ARMATURE':
        ob.data.pose_position = 'REST'
    elif ob.parent_type == 'BONE' and ob.parent and ob.parent_bone in ob.parent.data.bones:
        # Only bones that move something are written.
        ob.parent.data.bones[ob.parent_bone].use_deform = True
    if ob.type != 'MESH':
        continue
    if ob.data.users > 1:
        ob.data = ob.data.copy()
    for m in list(ob.modifiers):
        # An outline around the model, which games draw in their own way.
        is_outline = m.type == 'SOLIDIFY' and m.use_flip_normals
        if is_outline or (m.type != 'ARMATURE' and not m.show_viewport):
            ob.modifiers.remove(m)
        elif m.type in {'SUBSURF', 'MULTIRES'}:
            m.levels = min(m.levels, 1) if len(ob.data.polygons) < 20000 else 0
    if ob.data.shape_keys and any(m.type != 'ARMATURE' for m in ob.modifiers):
        flatten(ob)

layer.update()
used = {slot.material for ob in layer.objects if ob for slot in ob.material_slots if slot.material}
notes = {'hidden': hidden, 'materials': {material.name: describe(material) for material in used}}
with open(os.path.join(out, 'notes.json'), 'w', encoding='utf-8') as file:
    json.dump(notes, file)
bpy.ops.export_scene.fbx(
    filepath=os.path.join(out, 'model.fbx'),
    object_types={'ARMATURE', 'MESH', 'OTHER', 'EMPTY'},
    use_mesh_modifiers=True,
    use_armature_deform_only=True,
    add_leaf_bones=False,
    bake_anim=False,
    path_mode='STRIP',
)
