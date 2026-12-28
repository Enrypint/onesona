# Sona for Content Warning

Wear your own avatar in front of the camera. Friends who have Sona see it, too, and so does your audience. For version 0.1.11 and later.

Nobody has played with this mod yet. It is built and checked against the game's published libraries only.

## Install

1. Install [BepInEx](https://github.com/BepInEx/BepInEx/releases) 5.4.21 or newer for Windows x64 (Mono) and start the game once.
2. Unpack `onesona-content-warning` from [the archive with all mods](https://github.com/Enrypint/onesona/releases/latest/download/Onesona_mods_for_manual_install.zip) into the `Content Warning` folder. It adds the folder
   `BepInEx/plugins/Sona`.

## Use

- Put `.sona` files or avatar folders into the avatars folder. A button in the menu opens it.
- Drag the avatar in the menu to turn it. The wheel of the mouse brings it closer.
- Press **F7**, or the **Avatars** button in the pause menu.
- Hold **Z** for a wheel with the avatar's toggles and reactions. Point with the mouse and let go.
  Or press **Z** shortly: the wheel stays, a click switches one thing after the other, a right click goes back, and **Z** or Escape closes
  it.
- Your avatar also stands small in a corner of the screen and does what you do. **Doll on the screen** under **Settings** moves it to
  another corner, resizes it or turns it off.
- The avatar's mouth moves when its player speaks. Emotes are the avatar's, too.
- Both keys can be changed in `BepInEx/config/dev.sona.contentwarning.cfg`.

## Multiplayer

Players with Sona see each other's avatars. They recognise each other by Steam id. Players without Sona see the normal diver.
[More about multiplayer](../../docs/multiplayer.md).

## Build

You need the .NET SDK 8 or newer and `sona_native.dll` from `cargo build --release -p sona-native`. The game is not needed.

```sh
dotnet build -c Release
```

After an update of the game, check that it still has everything the mod uses:

```sh
dotnet run --project ../unity/tools -- check bin/Release/netstandard2.1/Sona.ContentWarning.dll "<game>/Content Warning_Data/Managed"
```

## Known limits

- The face on the visor and hats are hidden while you wear an avatar.
- The avatar's hands and feet are where the diver's are, so it always has the size of a diver, and other proportions look stretched.
