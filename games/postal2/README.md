# Sona for POSTAL 2

Play POSTAL 2 as your own avatar: its paws hold the shovel, its body shows in third person and on the ground when you die.

The game only accepts its own model format, so a small program converts avatars before you play. It reads the bones of your
copy of the game and writes one package per avatar. No part of the game is copied.

> This mod has not been tried in the game yet. The list of what to check is at the end.

## Install

1. Unpack the [download](https://github.com/Enrypint/onesona/releases) for POSTAL 2 into the game's folder. If you play xPatch from its own `xPatch` folder, copy
   `Sona.int` and `Sona.rut` from `System` to `xPatch\System` as well.
2. Put `.sona` files into Sona's `avatars` folder, `%APPDATA%\Sona\avatars` on Windows.
3. Run `sona-postal2`. It finds the game through Steam or in Windows' list of programs and converts every avatar. Run it again
   when an avatar changes; the game may stay open. If the game is in `Program Files` and did not come from Steam, start the
   terminal as administrator, because Windows protects that folder.

```
sona-postal2 [--game <folder>] [<avatar.sona or folder>...]
```

## Use

Start with **New Game > Workshop > Mods**, add **Sona avatars** to the list on the right, and begin. The game counts this as a
modified game, so achievements are off.

- **F7** opens the menu: avatars with a preview, toggles, the doll, height, voice, and both keys.
- **B** shows the toggles in a circle. Hold it, move the mouse to one and let go.
- **The doll** in a corner of the screen is your avatar doing what you do. The menu moves it, resizes it or turns it off.

The avatar you picked in other games and its toggles are the first choice here too. Texture size also comes from there, when an
avatar is converted.

## How it works

| Folder | What it is |
|---|---|
| `converter` | Reads skeletons from the game and writes packages. `fit.rs` stands the avatar in the game's rest pose, `geometry.rs` cuts it into body, head and arms, `package.rs` and `skeletal.rs` know the file format. |
| `Sona` | The UnrealScript package. `SonaWearer` dresses a character and notices what happens to it, `SonaOutfit` applies looks, `SonaArms` puts the arms on the weapon, `SonaDoll` copies the finished pose of your character bone by bone, `SonaMenu` has the menu, the wheel and the keys. |

- **Arms** hang from the weapon's first bone and copy its animation in every frame. The game's hands are a material of the
  weapon, which is made invisible once the arms are there. Hands are at most a quarter larger than the Dude's and sleeves
  get thinner with them, so that they do not fill the screen.
- **Hits** are what the game deals as damage, also falls, fire and the pain when crack wears off. Health that is only set, for
  example after loading, makes no sound.
- **Blend shapes** do not exist in this game. Each shape becomes up to six bones that slide in a straight line.
- **Toggles** need no extra models: every part of the avatar has its own material slot.
- **Saving** takes the avatar off for a moment, so saved games do not depend on avatars. The one exception is a dead bystander
  with an avatar: such a save needs the version of the avatar it was made with, and may not load without it.

## Build

```sh
cargo build --release -p sona-postal2
```

`Sona.u` needs the game's own compiler, `UCC.exe`. Older copies of the game have it in `System`. For the others it comes with
**POSTed**, the free editor in the Tools section of Steam; name its folder instead of the game's then.

```
powershell -ExecutionPolicy Bypass -File build.ps1 -Game "C:\...\POSTAL2Complete"
```

The script compiles in a folder for temporary files, shows the errors or the finished `Sona.u`, and asks before it copies
anything into the game.

To try it at once: `Postal2.exe TestMap?Mutator=Sona.SonaMod`.

## Known limits

- The body has the Dude's proportions, because the game's animations carry the positions of his joints.
- With a weapon in each hand, the left one keeps the Dude's hand.
- Paradise Lost and multiplayer are not supported.
- Ears and tails sway, but do not collide with anything.
- Nothing in the game reports sleep, so reactions to it never play.
- Avatars can be converted while the game runs, but `Sona.u` cannot be replaced.
- Whether the game's fonts have Cyrillic letters depends on its language.

## To check in the game

1. The shovel: paws hold it, follow both swings, and are neither turned nor offset.
2. Idle, walking, weapon change, every other weapon, and the kick.
3. `ToggleView` in the console: body and head sit together, textures are right, the feet touch the ground.
4. Each toggle, in the menu and on the wheel.
5. The doll: walks, crouches, swings and blinks along, holds the same weapon, and is gone in third person, in menus and
   when you die.
6. A hit, a big hit, low health, fire, and death: sound, face, and the body on the ground.
7. Cop clothes on and off.
8. Save, load, and travel to another map.
9. Height set to the avatar's own, and bystanders with avatars.
10. Convert again while the menu is open.
