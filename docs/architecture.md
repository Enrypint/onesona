# Architecture

Sona is one engine with a thin mod per game. The engine knows everything about avatars and nothing about games. A mod
knows one game and nothing about avatars.

```mermaid
flowchart LR
    Studio["Studio<br/>(browser)"] -- ".sona" --> Folder["avatars folder"]
    Folder --> Engine
    Game["Game mod"] -- "pose, events" --> Engine["Engine<br/>(sona-native)"]
    Engine -- "vertices, draw list" --> Game
    Engine <-- "outfits, reactions" --> Relay["Relay"]
    Folder --> Converter["Converter"] -- "native models" --> Closed["Garry's Mod, POSTAL 2, Deadlock"]
```

| Folder | What it is |
|---|---|
| `crates/sona` | The engine: package format, model import, retargeting, springs, looks. No threads, no network. |
| `crates/sona-native` | The library that games load. Adds the avatars folder, settings, sound and multiplayer behind a C ABI. |
| `crates/sona-net` | Multiplayer: the client inside that library, and the relay. |
| `crates/sona-cli` | The `sona` command. `new` starts an avatar folder, `build` packs it. |
| `crates/sona-wasm` | The engine for the browser. |
| `studio` | The editor. |
| `games/<game>` | One mod per game. A `converter` folder in it turns avatars into the game's own model format. |
| `games/unity`, `games/java` | Code that the Unity mods share, and code that the Java mods share. |
| `avatars` | The sample avatars Pip and Rusk, also used by the tests. |

## How a frame is made

1. The mod reads the game's skeleton and passes one matrix per human bone, in the game's own units and axes.
2. `pose.rs` turns that into the avatar's pose. It compares both rest poses, so an A-pose rig can drive a T-pose
   avatar. It applies rotations only, so the avatar keeps its own proportions. A rig with `follow_joints` does the
   opposite: limbs stretch until the avatar's joints are where the game's are.
3. `spring.rs` swings ears, tails and cloth at a fixed 60 steps per second.
4. `instance.rs` applies blend shapes, skins the mesh and returns vertices in the game's space, with a list of
   index ranges and materials. The mod uploads the vertices and draws the list.

Skinning happens on the processor, so that every game can draw avatars with its own materials, lights and shadows. A frame
of the sample avatar, with 11,700 vertices, takes about 0.15 ms on a desktop processor from 2021.

## Looks

A toggle and a reaction are the same thing: a *look* that shows or hides parts, swaps materials and sets shapes. The
player switches toggles, the game switches reactions. The engine applies the active looks in order, and the last one
wins.

## Two ways into a game

- **Live**: the game loads the library and draws its vertices. Minecraft, Project Zomboid and the Unity games.
- **Converted**: a converter writes the avatar as a model in the game's format. Garry's Mod, POSTAL 2 and Deadlock,
  which load nothing else.

## Multiplayer

Games do not know about avatars, so players tell each other through a [relay](multiplayer.md). It keeps packages by
their hash. Each player names the others they see, and the relay reports what those wear, with which toggles. Names are
hashed before they leave the computer. A player who does not run Sona sees the game's own characters.
