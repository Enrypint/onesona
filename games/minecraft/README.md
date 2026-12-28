# Sona for Minecraft

Play Minecraft Java Edition as your own avatar. Needs Minecraft 26.4.1, Fabric Loader and Fabric API.

![Rusk and Pip run through a canyon](../../docs/images/minecraft.jpg)

## Install

Put `onesona-minecraft`, a `.jar` file from [the archive with all mods](https://github.com/Enrypint/onesona/releases/latest/download/Onesona_mods_for_manual_install.zip), into the `mods` folder of Minecraft. If your launcher keeps versions apart, take the `mods` folder of the version. Servers do not need it.

## Use

- **K**, or the button with the animal in the pause menu, opens the avatars: pick one, switch its toggles, choose whether others
  see it, and set up the rest. In the preview, drag to turn the avatar, drag with the right button to move it, scroll to come
  closer, and double-click to go back.
- **B** opens the wheel with the toggles and reactions of your avatar. An arc is thick when it is on and thin when it is off. Point
  at one, and the avatar in the middle tries it on.
  - Hold B, point and let go: this switches one thing.
  - Tap B, and the wheel stays. Click as many things as you like. B or Escape closes the wheel.
  - Names with a `>` open more. "Back" or a right click returns, and scrolling turns the page.
- Look down in first person to see your avatar's body. Its hands take what you hold.
- Under **View** you decide what Minecraft does with your avatars:
  - "First Person" goes back to arms only.
  - "Animations" lets avatars stand, walk and run in their own way. For everything else, such as sneaking, swimming or hitting, they
    copy Minecraft's characters.
  - "Armour on the Avatar" shows the armour that somebody wears, with its dyes and trims, as wide as the avatar is.
  - "Head Items on the Avatar" shows pumpkins, skulls and other blocks on the head.
- Name a mob after an avatar with a name tag, and it wears that avatar. A cow walks on all fours, a cat sits, a bat flies, and all are
  as large as the mob is. Everybody who has the avatar sees it.
- With [Simple Voice Chat](https://modrinth.com/plugin/simple-voice-chat), avatars move their mouths while their players
  speak. Without it, "Mouth moves with my microphone" in the settings does this for your own avatar.

Your `.sona` files go into the folder behind the button "Open Folder". Minecraft reloads them when they change.

![The wheel, trying on the red jacket](../../docs/images/wheel.jpg)

## Build

```sh
./gradlew build                 # needs Java 25 and Rust; the jar is in build/libs
./gradlew runClient             # starts the game with the mod
./gradlew runClientGameTest     # plays through a world and leaves screenshots in build/run/clientGameTest/screenshots
```

`-Pnatives=<folder>` takes finished libraries instead of building one. The folder has one subfolder per platform, such as
`windows-x64/sona_native.dll`, `linux-x64/libsona_native.so` and `macos-arm64/libsona_native.dylib`.

## Where things are

| File | Job |
|---|---|
| `Sona` | Starts the mod and runs once per frame |
| `State` | What the engine reports. Its C interface is in `../java` |
| `Avatars`, `Character` | Who wears what |
| `Pose` | From Minecraft's box models to the engine's bones |
| `Movement` | What an avatar does by itself |
| `Painter`, `Mesh` | All rendering |
| `Armour`, `Limb`, `Shape` | Armour that fits an avatar |
| `FirstPerson` | The body that the player sees below them |
| `Events` | Damage, death, fire, sleep |
| `Voice`, `VoiceChat` | How loud somebody speaks. `src/stubs` has what the mod uses of Simple Voice Chat |
| `gui` | The screen, the wheel and the doll on the screen |
| `mixin` | The hooks into Minecraft |

## Known limits

- Avatars do not show capes, or arrows stuck in the body. Baby zombies show no armour.
- Ears, snouts and thick fur stick out of helmets and chestplates.
- What mobs carry on their bodies disappears, such as saddles, wool and the block of an enderman. The ender dragon wears no avatar.
- In first person, items stay where Minecraft shows them while you look ahead or use them.
- Shader packs are untested. Avatars use Minecraft's own entity materials, so most should work.
- Spectators see normal skins, because Minecraft does not tell the others that somebody is watching.
- A spyglass is held in front of the Minecraft head, which can be off for very small or tall avatars.
