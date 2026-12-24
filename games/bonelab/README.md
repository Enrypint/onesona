# Sona for BONELAB

Wear your own avatar over the BONELAB avatar you play as. Your body, strength and hands stay those of the game's avatar; Sona
changes only what is seen. For the PC version on Steam.

Nobody has played with this mod yet. It is built and checked against the game's files only.

## Install

1. Install [MelonLoader](https://github.com/LavaGang/MelonLoader/releases) 0.7.3 or newer and start the game once.
2. Unpack the [download](https://github.com/Enrypint/onesona/releases) for BONELAB into the `BONELAB` folder. It adds files to `Mods` and `UserLibs`.

BoneLib is not needed.

## Use

- Put `.sona` files or avatar folders into `%AppData%\Sona\avatars`.
- Open the game's radial menu and choose **Avatars**. The page has your avatars, their toggles and the settings.
- **Toggles** in the radial menu switches the first eight toggles of the worn avatar.
- NPCs with a human body can wear an avatar, too. Choose it under **Settings**; it is off at first.
  The four nearest wear it.

## Multiplayer

With [LabFusion](https://github.com/Lakatrazz/BONELAB-Fusion), players who enter the same relay address see each other's avatars.
Players without Sona see the BONELAB avatar. An avatar's mouth moves when its player speaks.
[More about relays](../../docs/multiplayer.md).

## Build

You need the .NET SDK 8 or newer and `sona_native.dll` from `cargo build --release -p sona-native`. The game is not needed.

```sh
dotnet build -c Release
```

After an update of the game, check that it still has everything the mod uses:

```sh
dotnet run --project ../unity/tools -- check bin/Release/net6.0/Sona.Bonelab.dll "<game>/MelonLoader/Il2CppAssemblies"
```

`stubs/LabFusion` names the few parts of LabFusion that the mod uses, because LabFusion is not on NuGet.

## Known limits

- Sona avatars are not in the Body Mall, which only lists avatars that the game itself can load.
- An avatar with very different proportions than the BONELAB avatar under it looks stretched. Pick one of a similar build.
- The Body Mall's own mirror shows the BONELAB avatar.
- There is no blood on avatars.
- There is no paper doll as in the other games. In VR it may not stick to the view, and whether a small figure on the hand is in
  the way can only be judged with a headset on.
