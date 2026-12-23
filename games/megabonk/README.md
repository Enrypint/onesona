# Sona for Megabonk

Wear your own avatar instead of the character you picked. The character keeps its stats, weapon and hitbox. For version 1.0.49
and later.

Nobody has played with this mod yet. It is built and checked against the game's files only.

## Install

1. Install [BepInExPack IL2CPP](https://thunderstore.io/c/megabonk/p/BepInEx/BepInExPack_IL2CPP/) 6.0.788 and start the
   game once. The first start takes about half a minute and needs the internet.
2. Unpack the [download](https://github.com/Enrypint/onesona/releases) for Megabonk into the `Megabonk` folder. It adds the folder `BepInEx/plugins/Sona`.

On Linux, use the Windows version of the game with Proton.

## Use

- Put `.sona` files or avatar folders into the avatars folder. A button in the menu opens it.
- Drag the avatar in the menu to turn it.
- Press **F7** or the **Avatars** button in the main menu or while the game is paused.
- Hold **Z** during a run for a wheel with the avatar's toggles. Point with the mouse and let go.
- **Paper doll** under **Settings** shows your avatar small in a corner of the screen as well. It is off at first.
- Both keys can be changed in `BepInEx/config/dev.sona.megabonk.cfg`.

## Leaderboards

Runs in which you wore an avatar are not sent to the leaderboards. An avatar gives no advantage, but players report bans
for scores sent with mods. Sona does not touch your upload setting or the game's own check for mods.

## Build

You need the .NET SDK 8 or newer and `sona_native.dll` from `cargo build --release -p sona-native`. The game is not needed.

```sh
dotnet build -c Release
```

After an update of the game, check that it still has everything the mod uses:

```sh
dotnet run --project ../unity/tools -- check bin/Release/net6.0/Sona.Megabonk.dll "<game>/BepInEx/interop"
```

## Known limits

- The avatar walks, runs and falls by itself. It does not copy the character's own moves, since many are not human.
- Hats are hidden while you wear an avatar.
- The flash of a hit and the colours of status effects do not show on the avatar. Reactions of the avatar do.
- Attacks and kills trigger no reactions, because weapons fire all the time.
- The mod knows nothing about multiplayer mods. Other players look as those mods show them.
