# Avatar format

An avatar is a folder. A `.sona` file is that folder as a zip.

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
    "Hat": { "model": "hat.glb", "bone": "head", "position": [0, 0.2, 0], "rotation": [0, 0, 0], "scale": 1 }
  },
  "toggles": {
    "Hat": { "on": true, "show": ["Hat"] },
    "Winter coat": { "materials": { "Fur": "Fur Winter" } }
  },
  "reactions": {
    "Ouch": { "on": "damaged", "tier": "big", "seconds": 0.6, "play": ["sounds/ouch.ogg"], "shapes": { "aa": 1 } },
    "Knocked out": { "on": "dead", "show": ["Closed Eyes"], "hide": ["Eyes"] }
  }
}
```

An unknown key or name is an error that says where it is.

### Looks

Toggles and reactions share four fields.

| Field | Effect |
|---|---|
| `show` | Shows parts. A part named in any `show` stays hidden until something shows it. |
| `hide` | Hides parts. |
| `materials` | Draws one material instead of another. |
| `shapes` | Sets blend shapes or VRM expressions, from 0 to 1. |

A part is a mesh object of the model, or a prop. Toggles apply first, in the order they are written, then reactions.
When two looks disagree, the later one wins. An avatar has at most 64 toggles.

### Reactions

| `on` | When |
|---|---|
| `damaged` | A hit. `tier` narrows it to `small` or `big`; a big hit takes at least a quarter of full health. |
| `dying`, `attacking`, `killing` | Once, when it happens. |
| `dead`, `lowHealth`, `burning`, `sleeping` | For as long as it lasts. |

`seconds` is how long the look stays after an event. `play` lists sounds, one of which is picked at random.

### Springs

VRM models bring their own spring bones. For other models, name the first bone of each chain:

```json
"springs": { "Tail": { "bone": "Tail.001", "stiffness": 1, "drag": 0.4, "gravity": 0, "radius": 0.02 } }
```

### Changes for one game

`games/<game>.json` is a [merge patch](https://www.rfc-editor.org/rfc/rfc7396) over `sona.json`. This one moves the hat in
Minecraft and removes a toggle:

```json
{ "props": { "Hat": { "position": [0, 0.3, 0] } }, "toggles": { "Winter coat": null } }
```

The games are `minecraft`, `garrysmod`, `project-zomboid`, `schedule-one`, `megabonk`, `bonelab`, `postal2` and `deadlock`.

## Models

- VRM files work as they are. A `.glb` needs a humanoid skeleton with common bone names, such as those from Mixamo,
  Blender or Unity.
- Textures must be embedded, as PNG or JPEG.
- One unit is one metre.
