# Sona for Risk of Rain 2

Wear your own avatar as a survivor, in the lobby and in a run. Friends who have Sona see it, too. For version 1.5 and later.

It was played with version 1.5.1.

## Install

1. Install the [BepInExPack](https://thunderstore.io/package/bbepis/BepInExPack/) for Risk of Rain 2. The usual BepInEx starts too early
   for this game.
2. Put `Newtonsoft.Json.dll` from [Newtonsoft.Json](https://www.nuget.org/packages/Newtonsoft.Json/12.0.3) 12.0.3, folder
   `lib/netstandard2.0`, into `BepInEx/core`. The pack loads no mod without it, and the game has not brought it since version 1.5.1.
3. Unpack `onesona-risk-of-rain-2` from [the archive with all mods](https://github.com/Enrypint/onesona/releases/latest/download/Onesona_mods_for_manual_install.zip) into the `Risk of Rain 2` folder. It adds the
   folder `BepInEx/plugins/Sona`.

## Use

- Put `.sona` files or avatar folders into the avatars folder. A button in the menu opens it.
- Drag the avatar in the menu to turn it. The wheel of the mouse brings it closer.
- Press **F7** in the lobby or during a run, or the **Avatars** button there and in the pause menu.
- Hold **Z** for a wheel with the avatar's toggles and reactions. Point with the mouse and let go.
  Or press **Z** shortly: the wheel stays, a click switches one thing after the other, a right click goes back, and **Z** or Escape closes
  it. You can go on walking meanwhile, but not shoot.
- **Items on the avatar** under **Settings** hides what you have picked up. The game places it for the survivor's body, so on some avatars
  it can float or sink in.
- **Doll on the screen** under **Settings** shows your avatar small in a corner of the screen as well. It is off at first.
- **Mouth moves with my microphone** under **Settings** does what it says. It is off at first.
- Both keys can be changed in `BepInEx/config/dev.sona.riskofrain2.cfg`.

## Multiplayer

Players with Sona see each other's avatars. They recognise each other by their id on Steam or Epic. Players without Sona see the normal
survivor and can play along. [More about multiplayer](../../docs/multiplayer.md).

## How it works

| File | What it does |
|---|---|
| `People.cs` | Finds the figure of every player, gives avatars the game's own shader and keeps the light of a stage from changing their colours |
| `Survivor.cs` | Puts an avatar in the place of one figure: hides the costume, keeps the weapons, and tells the avatar what happens |
| `Mod.cs` | Starts it all and holds the game back while the menu or the wheel is open |

## Build

You need the .NET SDK 8 or newer and `sona_native.dll` from `cargo build --release -p sona-native`. The game is not needed.

```sh
dotnet build -c Release
```

After an update of the game, check that it still has everything the mod uses:

```sh
dotnet run --project ../unity/tools -- check bin/Release/netstandard2.1/Sona.RiskOfRain2.dll "<game>/Risk of Rain 2_Data/Managed"
```

## Known limits

- MUL-T, REX, Acrid, CHEF and the Heretic are not built like people. There the avatar walks by itself and holds no weapons.
- The Engineer has no joint for his head, so the avatar's head only follows its body.
- What is a part of a survivor disappears with them: the Captain's gun, the Loader's machine, the Drifter's bag, and backpacks.
- Weapons are recognised by their names. One of a survivor from another mod may be missing.
- In split screen, only the first player wears the avatar.
