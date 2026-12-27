# What the Unity mods share

All Unity games here use the same library for everything that is not about one game. A mod for another one adds 100 to 250 lines.

| Folder or file | What it is |
|---|---|
| `Sona.Unity` | The library: calls the engine, finds bones, draws avatars and blood, and holds the menu, the wheel, the preview and the doll. |
| `GameLook.cs` | Makes the menu look like the game by copying one of its buttons. Each mod compiles it itself. |
| `BepInEx5.cs` | Starts a mod in a game that runs on Mono: keys, mouse, menu, one call per frame. Each of those mods compiles it itself. |
| `figure` | A shader for the menu, the wheel and the doll, one for flat games, and what Unity compiled them to. `tests/BuildHost.cs` makes them again. |
| `stubs` | Empty versions of the assemblies that mods compile against. Each mod has more of them for its own game. |
| `tools` | Makes Unity's assemblies for mods out of NuGet packages, and checks a mod against an installed game. |
| `tests` | A small Unity player that takes pictures of the library at work. |
| `Unity.props` | Build settings that every project here imports. |

The library is built twice from one source: for .NET 6, for games that Unity compiled with IL2CPP, and for .NET Standard 2.1, for games
that run on Mono. Both files are called `Sona.Unity.dll`; their product name tells them apart. The library uses only names that begin
with `UnityEngine`, because MelonLoader renames everything else.

## Pictures

You need Unity 2022.3.22f1 with an active licence. No game is needed.

```powershell
tests/screenshots.ps1 -Native <path to sona_native.dll>
```

The first run builds the player, which takes a few minutes. Later runs take seconds. The script fails when an avatar is
missing from a picture. It cannot tell whether the avatar looks right, so look at the pictures.
