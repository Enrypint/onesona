# Sona for Deadlock

Take your own character and choose which hero to put it on. A small program builds one `.vpk` from your avatar and your copy of
the game. The game loads it from its addons folder like any other skin. Nothing is injected into the game.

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

- [Source 2 Viewer](https://github.com/ValveResourceFormat/ValveResourceFormat/releases), the command line version `cli-windows-x64`.
  It takes the hero out of your copy of the game.
- [CSDK 13](https://deadlockmodding.pages.dev/modding-tools/csdk-13), about 5 GB. The community put it together, and it contains
  Valve's compiler.

Sona contains nothing from either, and nothing from the game.

## Use

Unpack the [download](https://github.com/Enrypint/onesona/releases) for Deadlock anywhere and start `sona-deadlock.exe`. A page
opens in your browser:

1. The first time, name the folders of the two programs.
2. Choose an avatar on the left. New ones can be dropped onto the page.
3. Choose a hero in the middle, and the toggles on the right.
4. Press **Build**, which takes one to five minutes, and then **Install into the game**.

The page comes from the program itself and is reachable from your computer only. Keep the program's window open while you use it.
In Russian, the page shows the heroes under the names they have in the Russian game.

The same without the page:

```sh
sona-deadlock heroes
sona-deadlock build robin.sona --hero rem --viewer C:/tools/s2v --csdk D:/csdk13/Reduced_CSDK_13
sona-deadlock install robin_rem_dir.vpk
```

The folders are remembered, so name them once. `--toggles "Red jacket,Goggles"` switches exactly these on; without it the
avatar decides.

Installing copies the file to the first free number in `Deadlock/game/citadel/addons` while the game is closed. Your older build
for the same hero is replaced, other mods never are. If another mod is for the same hero, the page says so: the lowest number
wins, so keep only one of them.

The game reads that folder only if `game/citadel/gameinfo.gi` has this line in `SearchPaths`, above `Game citadel`:

```
Game citadel/addons
```

Updates of the game remove the line, and some make models look wrong. Then build again.

Skins are common in Deadlock and Valve has not said that they are allowed. You use them at your own risk.

## Heroes

Every hero has a small file in `heroes`. Bones, meshes, hitboxes and everything else come from the hero's model.

| Key | Meaning |
|---|---|
| `name`, `code` | The public name, and the name in the game's files |
| `portrait`, `model` | The game's picture of the hero, and its model |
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
| `tools.rs` | Runs Source 2 Viewer and the compiler |
| `page.rs`, `page/index.html` | The page and the small server behind it |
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

## To check in the game

1. The hero in the hero selection and in the shop: size, face, no pieces of the hero left.
2. Standing, running, sliding, jumping, climbing: feet on the ground, no stretched skin at shoulders and hips.
3. The weapon in the hand while shooting, reloading and in melee.
4. Ears and tail while running, stopping and turning.
5. Every ability of the hero, above all those that change its body.
6. Blinking, for heroes with a face.
7. Below a quarter of the health, and when dead: the parts and materials of `lowHealth` and `dead`, and back to normal afterwards.
8. The same hero on another player, near and far.
