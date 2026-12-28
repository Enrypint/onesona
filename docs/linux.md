# Linux and Steam Deck

Onesona for Linux is one file, too: [Onesona.AppImage](https://github.com/Enrypint/onesona/releases/latest/download/Onesona.AppImage). It is
made for SteamOS and other systems for PCs from 2022 or later.

It is new. So far it was tried on Ubuntu and Arch Linux, with Casualties: Unknown in Proton. Nobody has tried it on a Steam Deck
yet, so [tell us](https://discord.gg/hg2jFBYfBM) how it went.

## Start

1. Download the file. On a Steam Deck, switch to the desktop first.
2. Allow it to run: right-click it, then **Properties**, **Permissions**, **Is executable**. Or in a terminal: `chmod +x Onesona.AppImage`.
3. Start your game once in Steam and close it. Steam prepares a folder that the mod needs.
4. Open Onesona, choose the game and press **Install**.

Start the games from Steam as always, also in Gaming Mode. Their launch options stay as they are.

## Which games

| Games | Which version the mod is for |
|---|---|
| BONELAB, Casualties: Unknown, Content Warning, Garry's Mod, Lethal Company, Megabonk, PEAK, POSTAL 2, R.E.P.O., Risk of Rain 2, Schedule I, Valheim | The version for Windows, which Steam runs with Proton |
| Minecraft, Project Zomboid | The version for Linux |
| Black Mesa, Deadlock, Half-Life 2, Left 4 Dead 2, Portal 2 | Only on Windows, because the programs that build avatars for them exist only there |

Some games, such as Garry's Mod and Valheim, also have a version for Linux, and Steam prefers that one. Open the game's
properties in Steam, then **Compatibility**, and choose Proton. Onesona says so when a game needs it.

What does not work:

- **Steam from Flatpak or Snap.** It hides your folder with avatars from the games.
- **Minecraft launchers with folders of their own**, such as Prism Launcher. The program looks into `~/.minecraft`. You can still
  [install the mod by hand](../games/minecraft/README.md).

A `.blend` file needs Blender, and Onesona only finds one that starts with the command `blender`.

## Where things are

Your avatars are in `~/.local/share/Sona/avatars`. All games share them, those in Proton as well.

Proton gives every game a small Windows of its own and starts mod loaders only if it is told to. Onesona writes one line for that into
the settings of this Windows, `user.reg`, and removing the mod takes it out again. BONELAB and Schedule I also get .NET 6 from
Microsoft, which their mod loader needs, into the folder of the game.

## By hand

Take the mod from [the archive with all mods](https://github.com/Enrypint/onesona/releases/latest/download/Onesona_mods_for_manual_install.zip) and
install it as the README of the game says. Then open the game's properties in Steam and write this into the launch options, for games with BepInEx:

```sh
WINEDLLOVERRIDES="winhttp=n,b" %command%
```

For BONELAB and Schedule I, which use MelonLoader:

```sh
WINEDLLOVERRIDES="version=n,b" %command%
```
