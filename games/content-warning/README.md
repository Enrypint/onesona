# Sona for Content Warning

Wear your own avatar in front of the camera. Friends who have Sona see it, too, and so does your audience. For version 0.1.11 and later.

Nobody has played with this mod yet. It is built and checked against the game's published libraries only.

## Install

1. Install [BepInEx](https://github.com/BepInEx/BepInEx/releases) 5.4.21 or newer for Windows x64 (Mono) and start the game once.
2. Unpack the [download](https://github.com/Enrypint/onesona/releases) for Content Warning into the `Content Warning` folder. It adds the folder
   `BepInEx/plugins/Sona`.

## Use

- Put `.sona` files or avatar folders into the avatars folder. A button in the menu opens it.
- Drag the avatar in the menu to turn it.
- Press **F7**, or the **Avatars** button in the pause menu.
- Hold **Z** for a wheel with the avatar's toggles. Point with the mouse and let go.
- Your avatar also stands small in a corner of the screen and does what you do. **Paper doll** under **Settings** moves it to
  another corner, resizes it or turns it off.
- The avatar's mouth moves when its player speaks. Emotes are the avatar's, too.
- Both keys can be changed in `BepInEx/config/dev.sona.contentwarning.cfg`.

## Multiplayer

Players who enter the same relay address see each other's avatars. They recognise each other by Steam id. Players without
Sona see the normal diver. [More about relays](../../docs/multiplayer.md).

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
- The avatar's hands and feet are where the diver's are, which stretches avatars with other proportions.
