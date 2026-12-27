# Sona for Left 4 Dead 2

Take your own character and choose which of the eight survivors it replaces. A small program builds one `.vpk` from your avatar and
your copy of the game. The game loads it from its addons folder like any other survivor mod.

Nobody has played with this mod yet. It is built and checked with models of Garry's Mod, which has the same model compiler.

## What it can do, and what not

| | |
|---|---|
| Model | The avatar on the survivor's skeleton, with all of the survivor's animations, weapons and items on the belt |
| First person | The avatar's arms with what it wears on them |
| Ears, tail, hair | Swing with the game's own springs, about 50 joints |
| Face | Blinks, and moves its mouth when the survivor speaks |
| Toggles | Chosen before the build. Another choice is another build. |
| Reactions | None. The game does not tell a model what happens to it. |
| Proportions | The survivor's, so the avatar stretches to fit. Hits count where the survivor is. |
| Who sees it | Only you. Others see their own survivors. |

The voice, the name and the pictures stay the survivor's.

## Before you start

You need Valve's model compiler. It is free: in Steam, open **Library**, choose **Tools** in the list above your games, and install
**Left 4 Dead 2 Authoring Tools**. Onesona has a button for it.

## Use

```sh
sona-left4dead2 characters
sona-left4dead2 build robin.sona --as zoey
sona-left4dead2 install robin_zoey.vpk
```

The program finds the game and the compiler through Steam. If it does not, name them once with `--game` and `--compiler`.
`--toggles "Red jacket,Goggles"` switches exactly these on; without it the avatar decides.

Installing copies the file into `left4dead2/addons` while the game is closed. Your older build for the same survivor is replaced,
other mods never are. Turn the avatar on and off in the game under **Extras > Add-ons**.

Campaigns and other co-op modes accept such mods. In Versus, Scavenge and Versus Survival most servers turn them off, Valve's
own among them.

## How it works

`characters.json` has the survivors with the paths of their models. Everything else comes from [`games/source`](../source), which
all games with this engine share.

```sh
cargo build --release -p sona-left4dead2
```
