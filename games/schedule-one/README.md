# Sona for Schedule I

Wear your own avatar: the whole body for others and in the main menu, the arms in first person. For version 0.4.7 and later on
the default branch of the game.

Nobody has played with this mod yet. It is built and checked against the game's files only.

## Install

1. Install [MelonLoader](https://github.com/LavaGang/MelonLoader/releases) 0.7.3 or newer and start the game once.
2. Unpack the [download](https://github.com/Enrypint/onesona/releases) for Schedule I into the `Schedule I` folder. It adds files to `Mods` and `UserLibs`.

The Mono branches of the game (`alternate`) are not supported.

## Use

- Put `.sona` files or avatar folders into the avatars folder. A button in the menu opens it.
- Drag the avatar in the menu to turn it.
- Press **F7**, or the **Avatars** button in the main menu and the pause menu.
- Hold **Z** for a wheel with the avatar's toggles. Point with the mouse and let go.
- In first person your avatar also stands small in a corner of the screen and does what you do. **Paper doll** under **Settings**
  moves it to another corner, resizes it or turns it off.
- Both keys can be changed in `UserData/MelonPreferences.cfg`.

## Multiplayer

Players who enter the same relay address see each other's avatars. They recognise each other by Steam id. Players without
Sona see the normal characters. [More about relays](../../docs/multiplayer.md).

## Build

You need the .NET SDK 8 or newer and `sona_native.dll` from `cargo build --release -p sona-native`. The game is not needed.

```sh
dotnet build -c Release
```

After an update of the game, check that it still has everything the mod uses:

```sh
dotnet run --project ../unity/tools -- check bin/Release/net6.0/Sona.ScheduleOne.dll "<game>/MelonLoader/Il2CppAssemblies"
```

## Known limits

- Players who are far away turn into the game's flat pictures, which show the normal character.
- NPCs cannot wear avatars.
- Seeing your own body when you look down is not possible, because the game hides it in first person.
