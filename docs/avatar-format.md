# Avatar format

This page is for people who make avatars. To play, or to change clothes and colours, you do not need it: the editor in Onesona
does all of this with buttons and writes the files for you.

An avatar is a folder with a model and a description. Packed as a zip, it is a `.sona` file, which Onesona and the games open.

```
my-avatar/
  sona.json            what the avatar is and does
  my-avatar.vrm        the model: VRM 0.x, VRM 1.0 or a rigged .glb
  hat.glb              props, if any
  sounds/ouch.ogg      sounds, .ogg or .wav
  games/minecraft.json changes for one game, if any
```

During development, put the folder itself into the avatars folder. Games reload it when a file changes.

## sona.json

```json
{
  "id": "com.example.robin",
  "name": "Robin",
  "version": "1.0.0",
  "authors": ["You"],
  "license": "CC-BY-4.0",
  "model": "robin.vrm",
  "props": {
    "Hat": {
      "model": "hat.glb", "bone": "head",
      "position": [0, 0.2, 0], "rotation": [0, 0, 0], "scale": 1
    }
  },
  "toggles": {
    "Hat": { "on": true, "show": ["Hat"] },
    "Winter coat": { "materials": { "Fur": "Fur Winter" } }
  },
  "reactions": {
    "Ouch": {
      "on": "damaged", "tier": "big", "seconds": 0.6,
      "play": ["sounds/ouch.ogg"], "shapes": { "aa": 1 }
    },
    "Knocked out": { "on": "dead", "show": ["Closed Eyes"], "hide": ["Eyes"] }
  }
}
```

A misspelt key or name is reported together with its place in the file.

### Looks

A *toggle* is something that the player switches in the game, such as a hat. A *reaction* happens by itself, such as closed eyes
after a hit. Both say what changes on the avatar, with the same five fields:

| Field | Effect |
|---|---|
| `show` | Shows parts. A part named in any `show` stays hidden until something shows it. |
| `hide` | Hides parts. |
| `materials` | Draws one material instead of another. |
| `shapes` | Sets blend shapes or VRM expressions, from 0 to 1. |
| `group` | A name for looks that take each other's place, such as faces. |

A part is a mesh object of the model, or a prop. Toggles apply first, in the order they are written, then reactions.
When two looks disagree, the later one wins. An avatar has at most 64 toggles.

A toggle with `"on": true` is on until the player switches it. Of toggles with the same `group`, such as `"group": "Faces"`,
only one is on at a time. A reaction of that group puts their shapes back while it lasts, so that an angry face does not mix
with a smile.

### Parts and materials

These change what the model brings along, in every game. In the editor they are on the left.

```json
"parts": { "Jacket": { "hidden": true } },
"materials": {
  "Fur": { "hue": 30, "saturation": 1.2 },
  "Eyes": { "texture": "textures/eyes.png", "glow": "#20c0ff" }
}
```

A hidden part appears when a look shows it.

| Field of a material | Usual | Meaning |
|---|---|---|
| `copy` | | Makes a new material that begins like the one with this name, for toggles to use. |
| `texture` | | A picture in the package, PNG or JPEG, instead of the model's own. |
| `color` | | Multiplied with the picture. Colours are written like `#ff8800`. |
| `hue` | 0 | Shifts the colours of the picture, in degrees. |
| `saturation`, `brightness` | 1 | 0 is grey or black, 2 is twice as much. |
| `glow` | | Colour of the light it gives off. If the model has an emission map, the map says where. |
| `transparency` | | `none`, `cutout` for holes with sharp edges, or `blend` for glass. |
| `opacity`, `cutoff` | | For a `blend` and for a `cutout`, from 0 to 1. |
| `shading` | | `toon`, `lit`, `unlit`, which ignores light, or `metal`, which reflects its surroundings in the tint of `color` and does not use the picture. |
| `doubleSided` | | Whether the back of a surface can be seen. |

Everything you leave out stays as it is in the model. No game draws anything brighter than white, and some ignore
`glow` or `shading`.

### Reactions

| `on` | When |
|---|---|
| `damaged` | A hit. `tier` narrows it to `small` or `big`; a big hit takes at least a quarter of full health. |
| `dying`, `attacking`, `killing` | Once, when it happens. |
| `dead`, `lowHealth`, `burning`, `sleeping` | For as long as it lasts. |

`seconds` is how long the look stays after an event. `play` lists sounds, one of which is picked at random. Nobody cries out all
the time: `attacking` and `killing` sound only after 12 seconds of silence, small hits after 2, and scratches never do. The look
always changes.

### Springs

VRM models bring their own spring bones, and VRChat's PhysBones are translated when a prefab is opened. `springs` adds chains
or replaces those that the model has on the same bones. Only `bone` is needed:

```json
"springs": {
  "Tail": { "bone": "Tail.001", "stiffness": 0.15, "drag": 0.4, "gravity": [0, 0.1], "calm": 0.7 }
}
```

| Field | Usual | Meaning |
|---|---|---|
| `bone` | | The first bone of the chain. Its children follow. Human bones themselves never swing. |
| `skip` | `[]` | Bones to leave out, with all their children. |
| `stiffness` | 0.15 | How far a bone returns to its place in 1/60 of a second: 0 is not at all, 1 is at once. |
| `drag` | 0.4 | How much of its speed it loses in that time. |
| `gravity` | 0 | Pulls down. With the same value as `stiffness`, a bone hangs halfway down. Negative numbers pull up. |
| `falloff` | 0 | How much of the gravity is missing in the rest pose. |
| `hold` | 0 | How much a bone keeps pointing where it did while its root moves. |
| `calm` | 0.7 | How much of the character's walking the chain ignores. |
| `follow` | 0 | How much of any movement of its parent the chain ignores. |
| `radius` | 0.02 | Thickness in metres, for colliders. |
| `limit` | `null` | `{ "shape": "cone", "angle": 45 }`. A `hinge` turns back and forth only. A `window` has another angle in `side`. `rotation` turns all of it, with an angle or a list for each axis. |
| `fork` | `first` | Where a bone with several children points: at the `first` or at their `middle`. With `still` it does not move. |
| `end` | `null` | Where the last bone ends, relative to its start. Without it, the bone counts as 7 cm long. `[0, 0, 0]` keeps it still. |
| `colliders` | `[]` | Names of the colliders that stop the chain. |

Numbers go from 0 to 1. All but `calm` and `follow` can also be lists, spread evenly from the first bone to
the last, even if that one has physics of its own.

```json
"colliders": {
  "Leg": {
    "bone": "leftUpperLeg", "shape": "capsule",
    "radius": 0.06, "height": 0.4, "position": [0, -0.2, 0]
  }
}
```

A collider is a `sphere`, a `capsule` or a `plane`, turned by `rotation`. With `inside`, it keeps bones in, not out.

### Bones

If the names in the model do not say which bone is which, list them under `bones`: first the human bone, then the model's name
for it. An empty name means that the model has no such bone.

```json
"bones": { "leftHand": "Bone.014", "jaw": "" }
```

### Changes for one game

`games/<game>.json` is a [merge patch](https://www.rfc-editor.org/rfc/rfc7396) over `sona.json`. This one moves the hat in
Minecraft and removes a toggle:

```json
{
  "props": { "Hat": { "position": [0, 0.3, 0] } },
  "toggles": { "Winter coat": null }
}
```

The names of the games are those of the folders in [`games`](../games), such as `minecraft` or `garrysmod`.

## Models

- VRM files work as they are. A `.glb` needs a humanoid skeleton with common bone names, such as those from Mixamo,
  Blender, Unity, Unreal or Source. For other names, choose the bones in the editor.
- Textures must be embedded, as PNG or JPEG.
- One unit is one metre.

## Other formats

Onesona and `sona new` turn other models into a `.glb` with everything in it. The original file is not needed afterwards.

| File | What comes along |
| --- | --- |
| `.unitypackage` | Looks as in Unity: materials, clothes that are switched off, blend shapes, the bones Unity knows, and physics from PhysBones or Dynamic Bones. |
| `.fbx` | The model with its blend shapes. Textures are found beside it by their names, also as `.psd` or `.tga`. |
| `.blend` | The same, and materials as Blender shows them. Blender itself has to be installed. |
| `.zip`, `.7z`, `.rar` or a folder | The best of what is inside. Archives with a password or in several parts have to be unpacked first. |

- With several packages or models in a file, Onesona shows a picture of each to choose from. On the command line, `--which` names
  them: first the package, then the model in it.
- Every button of VRChat's menu that shows, hides, recolours or reshapes something becomes a toggle, and so does every face
  that belongs to a gesture. Faces are one group. Onesona plays the avatar's animator to find out what they do.
- What VRCFury adds only at the upload comes along as well: its toggles, its animators, and clothes on the bones of the body.
- Things held by a parent constraint, such as a sword in a hand, are attached to whatever holds them. Other constraints
  are dropped.
- Faces whose names say enough, such as `Anger` or `Surprise`, become reactions to events in games as well. Without such names,
  the shapes that a face moves decide.
- Any other part that is switched off becomes a toggle, too.
- PhysBones move as in VRChat, with their limits, curves and colliders. Stretching and grabbing do not come along.
- Bones named like tails, ears or hair swing when the file has no physics.
- From a shader, the texture, colour, emission and transparency are kept, and the hue shift of lilToon and Poiyomi. Outlines,
  matcaps and animations are not.
- Textures shrink to 2048 pixels, and further if the model would not fit through multiplayer.
