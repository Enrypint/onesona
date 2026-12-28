# Sona for Megabonk

Wear your own avatar instead of the character you picked. The character keeps its stats, weapon and hitbox. For version 1.0.49
and later.

Avatars were tried in real runs. Nobody has played with the mod for long yet.

## Install

1. Install [BepInExPack IL2CPP](https://thunderstore.io/c/megabonk/p/BepInEx/BepInExPack_IL2CPP/) 6.0.788 and start the
   game once. The first start takes about half a minute and needs the internet.
2. Unpack `onesona-megabonk` from [the archive with all mods](https://github.com/Enrypint/onesona/releases/latest/download/Onesona_mods_for_manual_install.zip) into the `Megabonk` folder. It adds the folder `BepInEx/plugins/Sona`.

[On Linux](../../docs/linux.md), use the Windows version of the game with Proton.

## Use

- Put `.sona` files or avatar folders into the avatars folder. A button in the menu opens it.
- Drag the avatar in the menu to turn it. The wheel of the mouse brings it closer.
- Press **F7**, which pauses a run, or the **Avatars** button in the main menu and in the pause menu.
- Hold **Z** during a run for a wheel with the avatar's toggles and reactions. Point with the mouse and let go.
  Or press **Z** shortly: the wheel stays, a click switches one thing after the other, a right click goes back, and **Z** or Escape closes
  it.
- **Doll on the screen** under **Settings** shows your avatar small in a corner of the screen as well. It is off at first.
- **Mouth moves with my microphone** under **Settings** does what it says. It is off at first.
- Both keys can be changed in `BepInEx/config/dev.sona.megabonk.cfg`.

## Leaderboards

Sending scores with a mod can get you banned, even though an avatar gives no advantage. So runs in which you wore one are
not sent to the leaderboards. To send them anyway, switch off **Do not send scores with an avatar** under **Settings**. Sona
does not touch the game's own upload setting or its check for mods.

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
- Escape closes the wheel and pauses the run at once.
- The mod knows nothing about multiplayer mods. Other players look as those mods show them.
