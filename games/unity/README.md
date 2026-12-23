# What the Unity mods share

BONELAB, Megabonk and Schedule I use the same library for everything that is not about one game.

| Folder or file | What it is |
|---|---|
| `Sona.Unity` | The library: calls the engine, finds bones, draws avatars, and holds the menu, the wheel, the preview and the doll. |
| `GameLook.cs` | Makes the menu look like the game by copying one of its buttons. Each mod compiles it itself. |
| `stubs` | Empty versions of the assemblies that mods compile against. Each mod has more of them for its own game. |
| `tools` | Makes Unity's assemblies for mods out of NuGet packages, and checks a mod against an installed game. |
| `tests` | A small Unity player that takes pictures of the library at work. |
| `Unity.props` | Build settings that every project here imports. |

All three games and both mod loaders, BepInEx and MelonLoader, get the same `Sona.Unity.dll`. That is why it uses only names
that begin with `UnityEngine`: MelonLoader renames everything else.

## Pictures

You need Unity 2022.3.22f1 with an active licence. No game is needed.

```powershell
tests/screenshots.ps1 -Native <path to sona_native.dll>
```

The first run builds the player, which takes a few minutes. Later runs take seconds. The script fails when an avatar is
missing from a picture. It cannot tell whether the avatar looks right, so look at the pictures.
