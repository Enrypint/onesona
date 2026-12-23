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
2. Unpack the [download](https://github.com/Enrypint/onesona/releases) for Project Zomboid into the folder `Zomboid` in your
   user folder. It adds the folder `mods/Sona`.
3. Turn on Sona in the game's mod list. ZombieBuddy asks whether it may load `Sona.jar`.

Java mods run with all the rights you have on your computer. The Indie Stone does not support them.

## Use

- Put `.sona` files or avatar folders into the avatars folder. The Sona tab says where it is while the folder is empty.
- Open the character window and its **Sona** tab to choose an avatar and change everything else.
- Press **K** for a wheel with the avatar's toggles. The key can be changed in the options under Mods.
- **Doll on the screen** shows your avatar from the front in a corner, doing what you do. It is off at first.
- **Quality** is how often per second an avatar moves. Lower it if the game stutters.

## Multiplayer

The server has to list Sona in `Mods=`. Otherwise its file check turns players away. The server itself runs no code of
Sona and does not need ZombieBuddy.

Players who enter the same relay address in the tab see each other's avatars. They recognise each other by Steam id, so
this needs a server with Steam. [More about relays](../../docs/multiplayer.md).

## Build

You need JDK 25, Rust, your own copy of the game, and `ZombieBuddy.jar` 2.3.4.

```sh
./gradlew build -Pgame="<folder with projectzomboid.jar>" -PzombieBuddy="<path>/ZombieBuddy.jar"
```

The finished mod is in `build/Sona`.

## Known limits

- Corpses look like survivors. The game paints a corpse without saying whose it was.
- Zombies, and the second to fourth player on a split screen, stay as they are.
- Held items move to the avatar's hands but keep their size.
- Mods that replace the game's view of the world, such as Project Viewpoint and pz3d, do not show avatars in it.
- New versions of the game can break the mod. It then switches itself off and says so in the tab.
