# Sona for Minecraft

Play Minecraft Java Edition as your own avatar. Needs Minecraft 26.4.1, Fabric Loader and Fabric API.

![Pip next to a player with a normal skin](../../docs/images/minecraft.jpg)

## Install

Put the [download](https://github.com/Enrypint/onesona/releases), a `.jar` file, into the `mods` folder of Minecraft. Servers do not need it.

## Use

- **K** opens the avatars: pick one, switch its toggles, set up the paper doll and multiplayer.
- **B**, held, opens the toggle wheel. Each arc is a toggle: thick when it is on, thin when it is off. Point at one, and the
  avatar in the middle tries it on. Let go to keep it, or let go in the middle to change nothing. Scroll if there are more
  than ten.
- Name a zombie, skeleton, piglin or mannequin after an avatar with a name tag, and it wears that avatar. Everybody who has
  the avatar sees it.

Your `.sona` files go into the folder behind the button "Open Avatars Folder". Minecraft reloads them when they change.

![The toggle wheel, trying on the red jacket](../../docs/images/wheel.jpg)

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
| `Painter`, `Mesh` | All rendering |
| `Events` | Damage, death, fire, sleep |
| `gui` | The screen, the wheel and the paper doll |
| `mixin` | The hooks into Minecraft |

## Known limits

- Avatars do not show armour, capes, or arrows stuck in the body.
- In first person, the arm only appears where Minecraft shows one: with an empty hand or a map.
- Villagers and illagers have a different body and cannot wear avatars.
- Shader packs are untested. Avatars use Minecraft's own entity materials, so most should work.
- Spectators see normal skins, because Minecraft does not tell the others that somebody is watching.
- A spyglass is held in front of the Minecraft head, which can be off for very small or tall avatars.
