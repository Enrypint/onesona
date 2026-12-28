# Sona for R.E.P.O.

Wear your own avatar instead of a robot. Friends who have Sona see it, too. For version 0.5.4 and later.

The robots have no elbows, hands or real legs. The avatar takes over how a robot turns its body and head and where its arms point, and
walks on its own legs. When a robot breaks, the head of the avatar stays.

Nobody has played with this mod yet. It is built and checked against the game's published libraries only.

## Install

1. Install [BepInEx](https://github.com/BepInEx/BepInEx/releases) 5.4.21 or newer for Windows x64 (Mono) and start the game once.
2. Unpack `onesona-repo` from [the archive with all mods](https://github.com/Enrypint/onesona/releases/latest/download/Onesona_mods_for_manual_install.zip) into the `REPO` folder. It adds the folder
   `BepInEx/plugins/Sona`.

## Use

- Put `.sona` files or avatar folders into the avatars folder. A button in the menu opens it.
- Drag the avatar in the menu to turn it. The wheel of the mouse brings it closer.
- Press **F7**, or the **Avatars** button in the menus.
- Hold **Z** for a wheel with the avatar's toggles and reactions. Point with the mouse and let go.
  Or press **Z** shortly: the wheel stays, a click switches one thing after the other, a right click goes back, and **Z** or Escape closes
  it.
- Your avatar also stands small in a corner of the screen and does what you do. **Doll on the screen** under **Settings** moves it to
  another corner, resizes it or turns it off.
- The avatar's mouth moves when its player speaks.
- Both keys can be changed in `BepInEx/config/dev.sona.repo.cfg`.

## Multiplayer

Players with Sona see each other's avatars. They recognise each other by Steam id. Players without Sona see the normal robot.
[More about multiplayer](../../docs/multiplayer.md).

## Build

You need the .NET SDK 8 or newer and `sona_native.dll` from `cargo build --release -p sona-native`. The game is not needed.

```sh
dotnet build -c Release
```

After an update of the game, check that it still has everything the mod uses:

```sh
dotnet run --project ../unity/tools -- check bin/Release/netstandard2.1/Sona.Repo.dll "<game>/REPO_Data/Managed"
```

## Known limits

- The torch and the map float where the robot's hand would be, which can be beside the avatar's.
- The faces that players can make do not show on the avatar.
- Cosmetics are hidden while you wear an avatar.
