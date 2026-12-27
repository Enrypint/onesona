# Sona for Portal 2

Your own character in the place of Chell, whom you see through portals, or of Atlas or P-body in co-op. A small program builds one
`.vpk` from your avatar and your copy of the game.

Nobody has tried this with the real game yet, not even the program that builds it: the models of Portal 2 were not at hand. It is
checked with models of another game with the same engine.

## What it can do, and what not

| | |
|---|---|
| Model | The avatar on the character's skeleton, with all of the character's animations |
| First person | Nothing. The portal gun has no hands in this game. |
| Ears, tail, hair | Swing with the game's own springs |
| Toggles | Chosen before the build. Another choice is another build. |
| Proportions | The character's, so the avatar stretches to fit |
| Who sees it | Only you. In co-op your partner sees the usual robot. |

The robots are not built like humans. If the program does not find arms, legs and a head in a skeleton, it says so and lists the
bones. `characters.json` can name them: `"bones": { "leftUpperArm": "name of the bone" }`.

## Before you start

You need Valve's model compiler. It is free for owners of the game: in Steam, open **Library**, choose **Tools** in the list above your
games, and install **Portal 2 Authoring Tools - Beta**. Onesona has a button for it.

## Use

```sh
sona-portal2 characters
sona-portal2 build robin.sona --as chell
sona-portal2 install robin_chell.vpk
```

The program finds the game and the compiler through Steam. If it does not, name them once with `--game` and `--compiler`.

Installing copies the file into the folder `portal2_dlc3`, which the game loads after its own two additions, while the game is closed.
Your older build for the same character is replaced, other mods never are. To get rid of it, delete the file it names.

## How it works

`characters.json` has the characters with the paths of their models. Everything else comes from [`games/source`](../source), which
all games with this engine share.

```sh
cargo build --release -p sona-portal2
```
