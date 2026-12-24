# What the Source games share

Garry's Mod, Left 4 Dead 2 and their relatives have the same kind of models, textures and archives. This library writes them from an
avatar. It contains nothing from any game: skeletons and animations are read from the player's own copy.

| File | What it does |
|---|---|
| `skeleton.rs` | Stands an avatar in the rest pose of a game's character |
| `human.rs` | Finds the human bones in a skeleton by their names |
| `body.rs` | Prepares the mesh, the faces, the springs and the first-person arms |
| `smd.rs`, `compiler.rs` | Write what Valve's `studiomdl.exe` reads, and run it |
| `textures.rs` | Materials (VMT) and textures (VTF) |
| `mdl.rs`, `vpk.rs` | Read the game's models and archives |
| `replace.rs` | Puts an avatar in the place of a character |
| `game.rs`, `install.rs`, `program.rs` | What is known of a game, where a finished file goes, and the command line |

## How a character is replaced

The game keeps everything it relies on: the skeleton, attachments, hit boxes, limbs that reach for things, and the ragdoll come from
the original, bone by bone. Its animations stay in the original file, which goes into the archive under another name and is
included by the new one. Servers send the number of an animation instead of its name, so the new model lists all of them in the
original's order. Only the mesh, the face and the springs are new.

A game needs a `Game` with its places and a list of characters. `games/left4dead2` is the example.

`cargo test -p sona-source` checks what needs no game.
