# Sona for BONELAB

Wear your own avatar over the BONELAB avatar you play as. Your body, strength and hands stay those of the game's avatar; Sona
changes what is seen, and your size if you like. For the PC version on Steam.

## Install

1. Install [MelonLoader](https://github.com/LavaGang/MelonLoader/releases) 0.7.3 or newer and start the game once.
2. Unpack `onesona-bonelab` from [the archive with all mods](https://github.com/Enrypint/onesona/releases/latest/download/Onesona_mods_for_manual_install.zip) into the `BONELAB` folder. It adds files to `Mods` and `UserLibs`.

BoneLib is not needed.

## Use

- Put `.sona` files or avatar folders into `%AppData%\Sona\avatars`.
- Open the game's radial menu and choose **My avatar**. It has the toggles of the worn avatar and its reactions, each with its state.
  Entries with a **>** lead to more, and **Avatars** opens a panel with your avatars and the settings.
- **Size** makes you smaller or larger, from 50 to 200 percent. The game measures the new body as it measures every avatar, so your
  reach, weight and strength change, too. Without a Sona avatar you have the usual size.
- Your avatars are also in the game's own list, before the others: in the Body Mall, where the mirror shows them on your body, and
  under **Avatars** in the radial menu once the game offers that. One of the game's own avatars takes yours off.
- Bullets and blades leave blood on avatars, also on those of NPCs and other players. It is gone when you come back to life, in a new
  level and with another avatar.
- On the monitor your avatar stands in a corner and does what you do, for those who watch and for recordings. You do not see it in the
  headset. **Doll on the screen** under **Settings** moves it to another corner, resizes it or turns it off.
- What you see of yourself is up to you, for every avatar on its own. The first lines of **Settings** are **See my body**, or only your
  arms, **See my collar**, which is off because scarves can be right in front of your eyes, and **See my nose** at three heights. Mirrors
  and others always show all of you.
- NPCs with a human body can wear an avatar, too. Choose it under **Settings**; it is off at first.
  The four nearest wear it.

## Multiplayer

With [LabFusion](https://github.com/Lakatrazz/BONELAB-Fusion), players with Sona see each other's avatars. Players without Sona
see the BONELAB avatar. An avatar's mouth moves when its player speaks. Without LabFusion the settings have a switch that lets your
microphone move the mouth. [More about multiplayer](../../docs/multiplayer.md).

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

- In the game's list, Sona avatars are among all avatars only. Groups and the favourites of the body log have the game's own.
- An avatar with very different proportions than the BONELAB avatar under it looks stretched. Pick one of a similar build.
- Blood on another player stays until they get another body or avatar.
- The numbers in the Body Mall are those of the body under the avatar.
- What a new size does to your height in the eyes of other players depends on LabFusion.
