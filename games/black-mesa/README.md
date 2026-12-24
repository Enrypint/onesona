# Sona for Black Mesa

Your avatar's hands and sleeves on the weapons of Black Mesa. The game never shows Gordon Freeman himself.

Nobody has tried this with the real game yet, not even the program that builds it: the models of Black Mesa were not at hand. It is
checked with weapons of Half-Life 2, which has the same engine.

## What it can do, and what not

| | |
|---|---|
| Hands | On every weapon whose hands have bones. The program finds them by itself and leaves other weapons as they are. |
| Toggles | Chosen before the build. Another choice is another build. |
| Reactions, faces, springs | None. Only hands and sleeves are visible. |
| Proportions | The hands are as slim as Gordon's gloves, or they would hide the sights. |

## Use

```sh
sona-black-mesa build robin.sona --as gordon
sona-black-mesa install robin_gordon.vpk
```

The program finds the game through Steam and uses the model compiler that comes with it. If it does not, name them once with `--game`
and `--compiler`. `--toggles "Red jacket,Goggles"` switches exactly these on; without it the avatar decides.

Installing copies the file into `bms/custom` while the game is closed. Your older build is replaced, other mods never are. To get rid
of it, delete `sona_gordon.vpk` there.

## How it works

Everything comes from [`games/source`](../source), which all games with this engine share.

```sh
cargo build --release -p sona-black-mesa
```
