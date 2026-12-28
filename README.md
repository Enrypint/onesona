# Onesona

Your own avatar in games that were never made for it. You build it once and wear it in all of them.

**[onesona.app](https://onesona.app)** shows it in motion and has the download, the list of games and all guides. Questions, ideas and avatars
are welcome on **[Discord](https://discord.gg/hg2jFBYfBM)**.

![Rusk and Pip, the sample avatars, run through a canyon in Minecraft](docs/images/minecraft.jpg)

Onesona turns a VRM or GLB model into one `.sona` file. A mod for each game loads that file and puts the avatar on your
character. When you change the avatar, it changes in every game. The mods, the editor and the file format are called Sona.

> Inspired by [DigitalHeaven](https://pitr.dev/project/digitalheaven) by PITR and Molten. This is a separate open-source
> project: it is not affiliated with them and contains none of their code or art.

## Start

1. Download [Onesona.exe](https://github.com/Enrypint/onesona/releases/latest/download/Onesona.exe) for Windows and open it. It is one file and installs nothing
   on your computer. For Linux there is [Onesona.AppImage](docs/linux.md).
2. Under **Games**, choose a game and press **Install**. The program finds your games and gets the mod loader a game needs from its
   author. Removing the mod brings everything back.
3. Under **Avatars**, choose who you are. All games wear the same avatar.

The program asks once whether it may update by itself. Mods follow as soon as their games are closed.

![The page with the games](docs/images/app-games.png)

Windows may warn about the program, because it is new and not signed. Press **More info**, then **Run anyway**.

## Games

| Game | How it works | State |
|---|---|---|
| [Minecraft Java](games/minecraft) | Fabric mod | works in 26.4.1 |
| [Garry's Mod](games/garrysmod) | converts to a player model | works |
| [Project Zomboid](games/project-zomboid) | Java mod for Build 42 | in testing |
| [Schedule I](games/schedule-one) | MelonLoader mod | in testing |
| [Megabonk](games/megabonk) | BepInEx mod | in testing |
| [BONELAB](games/bonelab) | MelonLoader mod | in testing |
| [Lethal Company](games/lethal-company) | BepInEx mod | in testing |
| [R.E.P.O.](games/repo) | BepInEx mod | in testing |
| [PEAK](games/peak) | BepInEx mod | in testing |
| [Content Warning](games/content-warning) | BepInEx mod | in testing |
| [Valheim](games/valheim) | BepInEx mod | in testing |
| [Risk of Rain 2](games/risk-of-rain-2) | BepInEx mod | works |
| [Casualties: Unknown](games/casualties-unknown) | BepInEx mod, turns avatars into pixels | in testing |
| [Left 4 Dead 2](games/left4dead2) | replaces a survivor with a `.vpk` | in testing |
| [Half-Life 2](games/half-life2) | replaces a character or Gordon's hands with a `.vpk` | in testing |
| [Portal 2](games/portal2) | replaces a character with a `.vpk` | in testing |
| [Black Mesa](games/black-mesa) | replaces Gordon's hands with a `.vpk` | in testing |
| [POSTAL 2](games/postal2) | converts to game packages | works |
| [Deadlock](games/deadlock) | replaces heroes, one `.vpk` for each | works |

*In testing* means that the mod is finished and its parts are tested, but hardly anybody has played with it yet. The README in
each folder says what the mod can do and what not, and how to install it by hand.

## What it does

- Copies the game's movements to your avatar and keeps the avatar's own proportions
- Moves ears, tails, hair and scarves with spring physics
- Switches clothes, colours, props and faces from a menu or a wheel, several in one go
- Reacts to damage, fire, sleep and death with faces and sounds, or when you ask it to
- Moves its mouth when you speak: in Lethal Company, R.E.P.O., PEAK, Content Warning, BONELAB and Garry's Mod to everybody, in
  Minecraft with Simple Voice Chat, and elsewhere on your own screen if you let it hear your microphone
- Shows you your avatar in a corner of the screen, doing what you do, and in Minecraft your own body when you look down
- Takes the size you like, with a larger or smaller head and more or less swinging
- Lets one game differ from the others, for example with a prop in another place
- Shows your avatar to other players who have Onesona, [through onesona.app or a server of your own](docs/multiplayer.md): to
  everybody, to friends with a code, or to nobody

![The wheel in Minecraft, trying on a red jacket](docs/images/wheel.jpg)

A converted avatar can do less than this. The game's README says what.

## Make an avatar

In Onesona, drop a model onto the page **Avatars** and press **Edit**. Set it up, try it, save it. An avatar for VRChat works as
it was sold: a `.unitypackage`, an `.fbx` beside its textures, a `.blend`, or the whole `.zip`, `.7z` or `.rar`. So do `.vrm`
and `.glb`. [What each of them brings along](docs/avatar-format.md#other-formats) differs.

![The page with the avatars](docs/images/app-avatars.png)

![The editor with the sample avatar](docs/images/editor.png)

There are two sample avatars. Pip is small and uses every feature, so [its folder](avatars/pip) is a good place to start from.
[Rusk](avatars/rusk) is as tall as the characters of most games.

![Pip in four outfits](docs/images/pip.jpg)

![Rusk in four outfits](docs/images/rusk.jpg)

The same works on the command line, with [Rust](https://rustup.rs) 1.93 or newer and a C compiler. `new` starts a folder with the model and its
settings, and `build` packs the folder into a `.sona` file:

```sh
cargo run -p sona-cli -- new model.fbx my-avatar
cargo run -p sona-cli -- build my-avatar
```

The settings are one short JSON file, described in [Avatar format](docs/avatar-format.md).

## Without the program

The program does all of this for you, on Windows and on [Linux](docs/linux.md). If you like to do it yourself:

1. Get the mod for your game from [the archive with all mods](https://github.com/Enrypint/onesona/releases/latest/download/Onesona_mods_for_manual_install.zip). Its README says how to
   install it.
2. Put a `.sona` file into the avatars folder: `%APPDATA%\Sona\avatars` on Windows, `~/.local/share/Sona/avatars` on
   Linux, also for games in Proton.
3. Choose the avatar in the game's Sona menu. The other games remember the choice.

There is no version for macOS.

## How it is built

One Rust library knows everything about avatars: loading, posing, physics, outfits, sound and network. A mod only tells it
where the character's bones are and draws the triangles that come back.

- [Architecture](docs/architecture.md)
- [Adding a game](docs/adding-a-game.md)

```sh
cargo test --all-features              # everything written in Rust
cargo build --release -p sona-native   # the library that the mods load
```

On Linux, both need the ALSA headers (`libasound2-dev` on Debian and Ubuntu).

## Licence

[MIT](LICENSE). The sample avatars Pip and Rusk are [CC0](https://creativecommons.org/publicdomain/zero/1.0/). The games
belong to their owners, who have nothing to do with this project.
