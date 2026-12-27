# Sona for Half-Life 2

Your own character in Half-Life 2 and its episodes. The game never shows Gordon Freeman, so there are two ways to be in it: your
avatar's hands on all weapons, or your avatar in the place of somebody you meet, such as Alyx.

Nobody has played with this mod yet. It is built and checked with the real models of Half-Life 2, which Garry's Mod contains.

## What it can do, and what not

| | |
|---|---|
| `gordon` | The avatar's hands and sleeves on every weapon and on the bugbait |
| `alyx`, `barney`, `breen`, `eli`, `gman`, `grigori`, `kleiner`, `magnusson`, `mossman` | The avatar plays this part, with all animations, expressions and speech |
| Ears, tail, hair | Swing with the game's own springs |
| Face | Blinks, and moves its mouth when the character speaks |
| Toggles | Chosen before the build. Another choice is another build. |
| Reactions | None. The game does not tell a model what happens to it. |
| Proportions | The character's, so the avatar stretches to fit. Hands are as slim as Gordon's gloves, or they would hide the sights. |

Voices and names stay the character's. All of them can be installed side by side, also with different avatars.

## Before you start

You need Valve's model compiler. The program uses the one of Garry's Mod if you have that game. Otherwise it is free: in Steam, open
**Library**, choose **Tools** in the list above your games, and install **Source SDK Base 2013 Singleplayer**.
Onesona has a button for it.

## Use

```sh
sona-half-life2 characters
sona-half-life2 build robin.sona --as gordon
sona-half-life2 install robin_gordon.vpk
```

The program finds the game and the compiler through Steam. If it does not, name them once with `--game` and `--compiler`.
`--toggles "Red jacket,Goggles"` switches exactly these on; without it the avatar decides.

Installing copies the file into `hl2/custom` while the game is closed. Your older build for the same character is replaced, other mods
never are. To get rid of it, delete `sona_<character>.vpk` there.

## How it works

`characters.json` has the characters with the paths of their models. Everything else comes from [`games/source`](../source), which
all games with this engine share.

Half of the weapons are held by stiff gloves without finger bones. All gloves of the game are the same mesh, and one model has it with
every bone, so the program compares the two and finds out how each weapon is held (`gloves.rs`).

```sh
cargo build --release -p sona-half-life2
```

With Garry's Mod installed, this builds Alyx and Gordon's hands and compares them with the originals:

```powershell
$env:SONA_HALF_LIFE2 = "C:\Program Files (x86)\Steam\steamapps\common\GarrysMod\sourceengine"
$env:SONA_STUDIOMDL = "C:\Program Files (x86)\Steam\steamapps\common\GarrysMod\bin\win64\studiomdl.exe"
cargo test -p sona-half-life2 -- --ignored
```
