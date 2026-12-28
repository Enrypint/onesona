# Sona for Project Zomboid

Wear your own avatar instead of the survivor, in the world and in the character window. For Build 42.23.

Nobody has played with this mod yet. It is built and checked against the game's files only.

## Install

1. Install ZombieBuddy 2.3.4, which lets the game load Java mods. This is necessary once.
   - With Steam: subscribe to [ZombieBuddy](https://steamcommunity.com/sharedfiles/filedetails/?id=3619862853) and run
     the installer that its page links to.
   - Without Steam, for example from GOG: put
     [`ZombieBuddy.jar`](https://github.com/zed-0xff/ZombieBuddy/releases/tag/v2.3.4) and
     [`zbNative.dll`](https://github.com/zed-0xff/ZombieBuddy/releases/tag/v2.3.3) next to `ProjectZomboid64.exe`. Then
     add the line `"-agentlib:zbNative",` directly below `"vmArgs": [` in `ProjectZomboid64.json`. The first `vmArgs` in
     the file is the right one. An update of the game may undo this.
2. Unpack `onesona-project-zomboid` from [the archive with all mods](https://github.com/Enrypint/onesona/releases/latest/download/Onesona_mods_for_manual_install.zip) into the folder `Zomboid` in your
   user folder. It adds the folder `mods/Sona`.
3. Turn on Sona in the game's mod list. ZombieBuddy asks whether it may load `Sona.jar`.

Java mods run with all the rights you have on your computer. The Indie Stone does not support them.

## Use

- Put `.sona` files or avatar folders into the avatars folder. The Sona tab says where it is while the folder is empty.
- Press **F7**, or **Change** next to the avatar on the **Info** page, to choose an avatar and its clothes. It is the **Sona** tab of
  the character window.
- Hold **K** for a wheel with the avatar's toggles and reactions. Clicks switch as many as you like, and a short press keeps it
  open. Both keys can be changed in the options under Mods.
- **Settings** in the tab has the size of your avatar, the sound, and a doll in a corner of the screen that does what you do.
- **Avatars in the world** and **Avatars in windows** are how often per second avatars move there. Lower it if the game stutters.

## Multiplayer

The server has to list Sona in `Mods=`. Otherwise its file check turns players away. The server itself runs no code of
Sona and does not need ZombieBuddy.

Players with Sona see each other's avatars. They recognise each other by Steam id, so this needs a server with Steam. [More
about multiplayer](../../docs/multiplayer.md).

## Build

You need JDK 25 and Rust.

```sh
./gradlew build
```

The finished mod is in `build/Sona`. `src/stubs` names the few parts of the game and of ZombieBuddy that the mod uses, because neither
may be passed on. If the mod needs another one, add it there as the game has it, which `javap -cp projectzomboid.jar` tells.

## Known limits

- Zombies that were not players, and the second to fourth player on a split screen, stay as they are.
- Held items move to the avatar's hands but keep their size.
- Mods that replace the game's view of the world, such as Project Viewpoint and pz3d, do not show avatars in it.
- New versions of the game can break the mod. It then switches itself off and says so in the tab.
