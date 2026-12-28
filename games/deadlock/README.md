# Sona for Deadlock

Take your own characters and choose which heroes to put them on. A small program builds one `.vpk` for each hero from your avatar
and your copy of the game. The game loads them like any other skin. Nothing is injected into the game.

It has been played with Pip in the place of Haze. All other heroes are built the same way.

## What it can do, and what not

| | |
|---|---|
| Model | The avatar on the hero's skeleton, with all of the hero's animations and weapons |
| Ears, tail, hair | Swing with the game's own physics |
| Face | Blinks and opens its mouth with heroes that do: Rem, Victor and Billy |
| Toggles | Chosen before the build. Another choice is another build. |
| Reactions | `lowHealth` and `dead` swap materials and show or hide parts. The game tells materials nothing about hits, kills or attacks, and faces and sounds do not react. |
| Proportions | The hero's. Joints, height of the camera and hitboxes stay, so the avatar stretches to fit. |
| Who sees it | Only you, and on every player of that hero. |

## Before you start

Onesona gets both of these before the first build. Without it, download and unpack them yourself:

- [Source 2 Viewer](https://github.com/ValveResourceFormat/ValveResourceFormat/releases), the command line version `cli-windows-x64`.
  It takes the hero out of your copy of the game.
- [CSDK 13](https://deadlockmodding.pages.dev/modding-tools/csdk-13), 1.7 GB, or 6 GB unpacked. The community put it together,
  and it contains Valve's compiler.

Sona contains nothing from either, and nothing from the game.

## Use

In [Onesona](../../app), open **Games** and choose Deadlock. Then:

1. Pick a hero by the picture. Hold Ctrl, or tick the box in the corner, to pick several.
2. Choose the avatar. Beside the heroes you see how it will look: with the clothes, the head and the physics that it has under
   **Avatars**.
3. Press **Add to the game**. A build takes from ten seconds to a few minutes. You can already pick the next heroes and another
   avatar: builds wait in a queue. If the game is open, they go into it as soon as you close it.

**Restore the character** takes an avatar out again, and the switch **Avatars in the game** hides all of them without deleting
anything. When you edit an avatar, or an update of the game changes a hero, the page offers to build those again.

The first time, the button downloads the two programs, 1.8 GB. You can stop and go on later. Onesona keeps only what a build needs,
about 2 GB, and removing Sona from Deadlock deletes it. If you have them already, press **Choose the folder**.

In Russian, the heroes have the names of the Russian game.

The same without Onesona, with `sona-deadlock.exe` out of `onesona-deadlock` from
[the archive with all mods](https://github.com/Enrypint/onesona/releases/latest/download/Onesona_mods_for_manual_install.zip):

```sh
sona-deadlock heroes
sona-deadlock build robin.sona --hero rem --viewer C:/tools/s2v --csdk D:/csdk13/Reduced_CSDK_13
sona-deadlock install robin_rem_dir.vpk
```

The folders are remembered, so name them once. `--toggles "Red jacket,Goggles"` switches exactly these on; without it the
avatar decides.

Avatars have a folder of their own, `Deadlock/game/citadel/onesona`. The game searches it first, so an avatar wins over every skin of
its hero in `addons`, and the skin is back when you take the avatar out. Files of other mods are never touched.

The game reads that folder only if `game/citadel/gameinfo.gi` has these lines at the top of `SearchPaths`. Onesona adds them with the
first avatar, and leaves out the last two if they are there:

```
Game citadel/onesona
Mod citadel
Write citadel
```

Without the last two, the game would take the first folder for its own and save files there. Updates of the game remove the lines, and
Onesona brings them back when you open it, unless you told it not to update automatically. Then press **Repair**. If `gameinfo.gi` is
damaged, Onesona lets Steam check the game's files.

Onesona knows its own files by their content. If one lies among other mods, even with another name, the page lists it and can delete
it.

Skins are common in Deadlock and Valve has not said that they are allowed. You use them at your own risk.

## Heroes

Every hero has a small file in `heroes`. Bones, meshes, hitboxes and everything else come from the hero's model. Who can be played,
and which model and picture a hero has, comes from the game itself: heroes that are new in an update appear without a file here.

| Key | Meaning |
|---|---|
| `name`, `code` | The public name, and the name in the game's files |
| `portrait`, `model` | The game's picture of the hero, and its model, for when the game cannot be asked |
| `keep` | Meshes to leave alone although they hang on the body, such as a gun on the hip |
| `hide` | Meshes to remove although they do not, such as a jacket |
| `faces` | Which shape of the avatar stands for a mesh with another face, such as closed eyes |

Mo & Krill, Rat King and Baba are missing, because their bodies are not human enough.

## How it works

| File | What it does |
|---|---|
| `fit.rs` | Stands the avatar in the hero's rest pose and shares its weight between the hero's bones |
| `mesh.rs` | Asks the engine what the avatar looks like in every state and writes that into a copy of the hero's mesh file |
| `material.rs` | Writes materials whose texture and visibility follow the hero's health |
| `patch.rs` | Puts meshes, bones and physics into the hero's model file and leaves the rest byte for byte |
| `hero.rs` | Asks the game for its heroes, and knows which of their bones and meshes are the body |
| `install.rs`, `archive.rs` | Put finished files into the game and recognise them there |
| `tools.rs` | Runs Source 2 Viewer and the compiler |
| `kv3.rs`, `dmx.rs` | Valve's file formats |

A mesh belongs to the body when it hangs on human bones. The avatar takes the place of one of them, a speck inside the body
replaces the others, and weapons stay.

```sh
cargo build --release -p sona-deadlock
```

## Known limits

- Hats and scarves of the hero disappear with the body, and so do effects that are drawn on it.
- Heroes that change their materials during an ability, such as Shiv and Yamato, do not show that.
- Portraits and the hero's name stay the hero's.
- The avatar has the same number of triangles at every distance.
- An avatar with a large head is taller than the hero, because the neck stays where the hero's is. Hits count where the hero is.
- A material can have one other look: if `lowHealth` and `dead` swap it for two different ones, only the first counts.
- Ears and tails do not collide with the body.
