# Onesona

Your own avatar in games that were never made for it. You build it once and wear it in all of them.

![Pip, the sample avatar, next to a player with a normal skin in Minecraft](docs/images/minecraft.jpg)

Onesona turns a VRM or GLB model into one `.sona` file. A mod for each game loads that file and puts the avatar on your
character. When you change the avatar, it changes in every game. The mods, the editor and the file format are called Sona.

> Inspired by [DigitalHeaven](https://pitr.dev/project/digitalheaven) by PITR and Molten. This is a separate open-source
> project: it is not affiliated with them and contains none of their code or art.

## Start

1. Download [Onesona.exe](https://github.com/Enrypint/onesona/releases) for Windows and open it. It is one file and installs nothing
   on your computer.
2. Press **Install** next to a game. The program finds your games, gets the mod loader a game needs from its author, and shows what
   it will do before it does it. Removing brings everything back.
3. Choose who you are under **Avatars**. All games wear the same avatar.

![The page with the games](docs/images/app-games.png)

Windows may warn about the program, because it is new and not signed.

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
| [Left 4 Dead 2](games/left4dead2) | replaces a survivor with a `.vpk` | in testing |
| [Half-Life 2](games/half-life2) | replaces a character or Gordon's hands with a `.vpk` | in testing |
| [Portal 2](games/portal2) | replaces a character with a `.vpk` | in testing |
| [Black Mesa](games/black-mesa) | replaces Gordon's hands with a `.vpk` | in testing |
| [POSTAL 2](games/postal2) | converts to game packages | works |
| [Deadlock](games/deadlock) | replaces a hero with a `.vpk` | works |

*In testing* means that the mod is finished and its parts are tested, but nobody has played with it yet. The README in each
folder says what the mod can do and what not, and how to install it by hand.

## What it does

- Copies the game's movements to your avatar and keeps the avatar's own proportions
- Moves ears, tails, hair and scarves with spring physics
- Switches clothes, colours, props and faces from a menu or a wheel
- Reacts to damage, fire, sleep and death with faces and sounds
- Moves its mouth when you speak, so far in Lethal Company, R.E.P.O., PEAK, Content Warning and BONELAB
- Shows you your avatar in a corner of the screen, doing what you do
- Lets one game differ from the others, for example with a prop in another place
- Shows your avatar to other players through a [relay](docs/multiplayer.md) that anyone can run

![The wheel in Minecraft, trying on a red jacket](docs/images/wheel.jpg)

A converted avatar can do less than this. The game's README says what.

## Make an avatar

In Onesona, drop a `.vrm` or `.glb` model onto the page **Avatars** and press **Edit**. Set it up, try it, save it.

![The page with the avatars](docs/images/app-avatars.png)

The same editor, [Sona Studio](studio), also runs as a website that uploads nothing. To run it you need
[Node.js](https://nodejs.org) 22.12 or newer and [Rust](https://rustup.rs) 1.91 or newer.

![Sona Studio with the sample avatar](docs/images/studio.jpg)

```sh
rustup target add wasm32-unknown-unknown
cd studio
npm install
npm run dev
```

There are two sample avatars. Pip is small and uses every feature, so [its folder](avatars/pip) is a good place to start from.
[Rusk](avatars/rusk) is as tall as the characters of most games.

![Pip in four outfits](docs/images/pip.jpg)

![Rusk in four outfits](docs/images/rusk.jpg)

Without the editor, `new` starts a folder with the model and its settings, and `build` packs the folder into a `.sona` file:

```sh
cargo run -p sona-cli -- new model.vrm my-avatar
cargo run -p sona-cli -- build my-avatar
```

The settings are one short JSON file, described in [Avatar format](docs/avatar-format.md).

## Without the program

On Linux and macOS, or if you like to do it yourself:

1. Get the mod for your game from the [downloads](https://github.com/Enrypint/onesona/releases). Its README says how to
   install it.
2. Put a `.sona` file into the avatars folder: `%APPDATA%\Sona\avatars` on Windows, `~/.local/share/Sona/avatars` on
   Linux, `~/Library/Application Support/Sona/avatars` on macOS.
3. Choose the avatar in the game's Sona menu. The other games remember the choice.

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
