# Sona for Valheim

Wear your own avatar as a Viking. Friends who have Sona see it, too. For version 0.221.12 and later.

Nobody has played with this mod yet. It is built and checked against the game's published libraries only.

## Install

1. Install [BepInEx](https://github.com/BepInEx/BepInEx/releases) 5.4.21 or newer for Windows x64 (Mono) and start the game once.
2. Unpack `onesona-valheim` from [the archive with all mods](https://github.com/Enrypint/onesona/releases/latest/download/Onesona_mods_for_manual_install.zip) into the `Valheim` folder. It adds the folder
   `BepInEx/plugins/Sona`.

## Use

- Put `.sona` files or avatar folders into the avatars folder. A button in the menu opens it.
- Drag the avatar in the menu to turn it. The wheel of the mouse brings it closer.
- Press **F7**, or the **Avatars** button in the pause menu.
- Hold **Z** for a wheel with the avatar's toggles and reactions. Point with the mouse and let go.
  Or press **Z** shortly: the wheel stays, a click switches one thing after the other, a right click goes back, and **Z** or Escape closes
  it. You stand still meanwhile.
- **Doll on the screen** under **Settings** shows your avatar small in a corner of the screen as well. It is off at first.
- **Mouth moves with my microphone** under **Settings** does what it says. It is off at first.
- Both keys can be changed in `BepInEx/config/dev.sona.valheim.cfg`.

## Multiplayer

Players with Sona see each other's avatars. They recognise each other by the id of their platform, for example Steam. Players
without Sona see the normal Viking. A dedicated server needs nothing. [More about multiplayer](../../docs/multiplayer.md).

## Build

You need the .NET SDK 8 or newer and `sona_native.dll` from `cargo build --release -p sona-native`. The game is not needed.

```sh
dotnet build -c Release
```

After an update of the game, check that it still has everything the mod uses:

```sh
dotnet run --project ../unity/tools -- check bin/Release/netstandard2.1/Sona.Valheim.dll "<game>/valheim_Data/Managed"
```

## Known limits

- Armour, capes, hair and beards are hidden while you wear an avatar. Weapons, shields and tools stay.
- Your own body on the ground is the avatar's, that of others the Viking's: the game does not say whose it is.
