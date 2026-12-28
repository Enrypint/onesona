# Sona for Schedule I

Wear your own avatar: the whole body for others and in the main menu, the arms in first person. For version 0.4.7 and later on
the default branch of the game.

Nobody has played with this mod yet. It is built and checked against the game's files only.

## Install

1. Install [MelonLoader](https://github.com/LavaGang/MelonLoader/releases) 0.7.3 or newer and start the game once.
2. Unpack `onesona-schedule-one` from [the archive with all mods](https://github.com/Enrypint/onesona/releases/latest/download/Onesona_mods_for_manual_install.zip) into the `Schedule I` folder. It adds files to `Mods` and `UserLibs`.

The Mono branches of the game (`alternate`) are not supported.

## Use

- Put `.sona` files or avatar folders into the avatars folder. A button in the menu opens it.
- Drag the avatar in the menu to turn it. The wheel of the mouse brings it closer.
- Press **F7**, or the **Avatars** button in the main menu and the pause menu.
- Hold **Z** for a wheel with the avatar's toggles and reactions. Point with the mouse and let go.
  Or press **Z** shortly: the wheel stays, a click switches one thing after the other, a right click goes back, and **Z** or Escape closes
  it.
- In first person your avatar also stands small in a corner of the screen and does what you do. **Doll on the screen** under **Settings**
  moves it to another corner, resizes it or turns it off.
- **Mouth moves with my microphone** under **Settings** does what it says. It is off at first.
- Both keys can be changed in `UserData/MelonPreferences.cfg`.

## Multiplayer

Players with Sona see each other's avatars. They recognise each other by Steam id. Players without Sona see the normal
characters. [More about multiplayer](../../docs/multiplayer.md).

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
