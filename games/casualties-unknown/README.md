# Sona for Casualties: Unknown

Play as your own avatar in a flat game. The mod turns the avatar into pixels while you play and cuts it into the limbs of the game's
character, so that the game can wound, bandage, dress and sever them as always.

Avatars were tried in the real game, version 1.1.0, with all three of its characters. Nobody has played with the mod for long yet.

## Install

1. Install [BepInEx 5](https://github.com/BepInEx/BepInEx/releases) for 64-bit Windows.
2. Unpack `onesona-casualties-unknown` from [the archive with all mods](https://github.com/Enrypint/onesona/releases/latest/download/Onesona_mods_for_manual_install.zip) into the `Casualties Unknown` folder. It adds
   the folder `BepInEx/plugins/Sona`.

## Use

- Put `.sona` files or avatar folders into the avatars folder. A button in the menu opens it.
- Press **F7** at any time, or the **Avatars** button in the main menu and the pause menu. The game does not pause for it.
- Hold **Z** for a wheel with the avatar's toggles and reactions. Point with the mouse and let go.
  Or press **Z** shortly: the wheel stays, a click switches one thing after the other, a right click goes back, and **Z** or Escape closes
  it. You can go on walking meanwhile.
- **Pixels** under **Settings** says how large the pixels of the avatar are: half as large as the game's, as large as the game's, or none.
- **Mouth moves with my microphone** under **Settings** does what it says. It is off at first. The mouth also moves when the character
  says something.
- Both keys can be changed in `BepInEx/config/dev.sona.casualtiesunknown.cfg`.

## How it works

| File | What it does |
|---|---|
| `Wearer.cs` | Reads where the limbs are, lets the avatar stand on whole feet, and gives every limb its picture |
| `Scenes.cs`, `poses.json` | Put the avatar into the menu, the loading screen and the endings, in the poses and the light of the originals |
| `Mod.cs` | Starts it all and holds the game back while the menu or the wheel is open |
| [`Cutout.cs`](../unity/Sona.Unity/Cutout.cs), [`Portrait.cs`](../unity/Sona.Unity/Portrait.cs) | Take the pictures of the limbs and of whole poses, for this and other flat games |

The avatar stands in space as in every other game, with ears and a tail that swing. The mod looks at it from the side and takes one picture
of each limb in every frame. The game draws these pictures instead of its own.

It shows what the game's character feels: the face and the ears are happy, sad, scared, focused, tired or asleep, and the mouth opens to
bark, eat, pant and scream.

In the main menu, on the loading screen and in the endings the avatar takes the place of the game's character. Each of the three characters
has poses of its own there, and `poses.json` describes the same ones. Hands and feet find their places with any proportions, and the engine
keeps limbs from going through each other.

## Build

You need the .NET SDK 8 or newer and `sona_native.dll` from `cargo build --release -p sona-native`. The game is not needed.

```sh
dotnet build -c Release
```

After an update of the game, check that it still has everything the mod uses:

```sh
dotnet run --project ../unity/tools -- check bin/Release/netstandard2.1/Sona.CasualtiesUnknown.dll "<game>/CasualtiesUnknown_Data/Managed"
```

## Known limits

- The screen for treating wounds and the choice of a character show the game's own ones. So do the slides at the beginning, the laboratory
  in one ending and the credits, where the character is painted into the picture.
- In some poses a wide sleeve or thick fur can still touch the body.
- Clothes of the game are drawn for a very thin body. A fluffy avatar shows around some of them.
- Joints sit where the game's are, so arms become longer than the avatar's own.
- An artificial limb is the game's own.
- Do not use it together with other mods that change the pictures of the character.
- In mods for playing together, others see the game's own character.
