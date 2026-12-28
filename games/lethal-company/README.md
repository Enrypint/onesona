# Sona for Lethal Company

Wear your own avatar as an employee of the Company. Friends who have Sona see it, too. For version 81 and later.

Nobody has played with this mod yet. It is built and checked against the game's published libraries only.

## Install

1. Install [BepInEx](https://github.com/BepInEx/BepInEx/releases) 5.4.21 or newer for Windows x64 (Mono) and start the game once.
2. Unpack `onesona-lethal-company` from [the archive with all mods](https://github.com/Enrypint/onesona/releases/latest/download/Onesona_mods_for_manual_install.zip) into the `Lethal Company` folder. It adds the
   folder `BepInEx/plugins/Sona`.

## Use

- Put `.sona` files or avatar folders into the avatars folder. A button in the menu opens it.
- Drag the avatar in the menu to turn it. The wheel of the mouse brings it closer.
- Press **F7**, or the **Avatars** button in the pause menu.
- Hold **Z** for a wheel with the avatar's toggles and reactions. Point with the mouse and let go.
  Or press **Z** shortly: the wheel stays, a click switches one thing after the other, a right click goes back, and **Z** or Escape closes
  it.
- Your avatar also stands small in a corner of the screen and does what you do. **Doll on the screen** under **Settings** moves it to
  another corner, resizes it or turns it off.
- Both keys can be changed in `BepInEx/config/dev.sona.lethalcompany.cfg`.

The avatar's mouth moves when its player speaks. Emotes, items in the hands and dead bodies are the avatar's, too. A masked
employee looks like the avatar of the player it copies.

## Multiplayer

Players with Sona see each other's avatars. They recognise each other by Steam id, so this does not work in LAN games. Players
without Sona see the normal employee. [More about multiplayer](../../docs/multiplayer.md).

## Build

You need the .NET SDK 8 or newer and `sona_native.dll` from `cargo build --release -p sona-native`. The game is not needed.

```sh
dotnet build -c Release
```

After an update of the game, check that it still has everything the mod uses:

```sh
dotnet run --project ../unity/tools -- check bin/Release/netstandard2.1/Sona.LethalCompany.dll "<game>/Lethal Company_Data/Managed"
```

## Known limits

- Cosmetics of other mods stay where they would be on the employee.
- A jetpack hangs where the employee's back is.
- Mods that replace the player's model themselves do not go together with this one.
