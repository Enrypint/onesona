# Onesona, the desktop program

One window that finds your games, puts Sona into them and dresses you.

| Page | What it does |
|---|---|
| Avatars | Your avatars. The chosen one is worn in every game. Its toggles, its size, head and physics, and the editor |
| Games | One page for each game: installs, repairs, updates and removes the mod, changes its options, and builds avatars for games that only load their own formats |
| Settings | Height, sound and textures, the avatar server, the language |

The pages and the editor are Svelte code in [`../studio`](../studio). The work is Rust.

| Folder | What it is |
|---|---|
| `installer` | The library that finds, installs, updates and removes. It has no window, and its tests use stand-in games. |
| `window` | The window and the commands that its pages call. |

## Rules it keeps

- An installation happens completely or not at all. Before the first change, the plan is written to `installed/<game>.json` in
  Sona's folder. If the computer goes off half way, the next start puts everything back.
- Files that Sona did not put there are never replaced without a yes, and removing gives them back.
- Mod loaders come from their authors over HTTPS. Their size and SHA-256 are in `installer/loaders.json`; anything else is
  thrown away. Installing never starts a download, it only unpacks it.
- Builds for Deadlock need two programs by other people, and they do start them: Source 2 Viewer and Valve's compiler from CSDK 13.
  They are in the same list, are downloaded when the player presses the button that says so, and stay in Sona's folder `tools`.
  Removing Sona from Deadlock deletes them.
- On Linux, mods go into the version for Windows, which Steam runs with Proton. The loader's library has the name of one that Wine
  brings along, so the line `"winhttp"="native,builtin"` goes into `user.reg` of the game's Proton, and out again on removal.
  Launch options in Steam stay as they are.
- The program runs without administrator rights. If Windows protects the folder of a game, Windows itself asks whether you may
  write into that one folder.
- Mods that it installed renew by themselves while their games are closed. Files that somebody changed, and mod loaders that would
  have to be downloaded, wait for a press on the button.
- If you allow it, it also asks GitHub for a newer version of itself, checks the file against the SHA-256 that GitHub names, takes
  its place and starts it.
- When you make an avatar private or delete it, it asks the avatar server to delete its copy, if this computer ever sent one there.
  The program sends nothing else anywhere. Games talk to the server by themselves, see [Multiplayer](../docs/multiplayer.md).

## Protected folders

Windows lets nobody write into `Program Files`. For a game there, the button is called **Allow and install**, and one program runs
as administrator, after Windows asked the player:

```bat
C:\Windows\System32\icacls.exe "<folder of the game>" /grant *<the player's number in Windows>:(OI)(CI)M
```

It adds one entry to the access list of that folder: this player may change the files in it. Everything after that, the
installation included, runs without administrator rights. The record of the game remembers the entry, and after Sona is removed,
**Protect it again** takes exactly that entry away, with the same question:

```bat
C:\Windows\System32\icacls.exe "<folder of the game>" /remove:g *<the player's number in Windows>
```

If the player says no, nothing changes.

## A new game

Add `games/<game>/install.json`. `installer/src/game.rs` explains every key.

```json
{
  "name": "Megabonk",
  "steam": 3405340,
  "has": ["Megabonk.exe", "GameAssembly.dll"],
  "runs": ["Megabonk.exe"],
  "loaders": ["bepinex-6"],
  "engine": "BepInEx/plugins/Sona",
  "open": { "en": "Press F7.", "ru": "Нажмите F7." }
}
```

Games that load no foreign code get `"builds": true` instead: their avatars come out of a converter, and `window/src/builds.rs`
calls it. If such a game needs no files of ours at all, the page Games leads to the page Avatars.

`linux` holds what is different there: its keys take the place of the others. `only_windows` leaves a game out on Linux, because its
builds need programs for Windows.

`options` lists the settings of the mod that the page Games can change, with what they are before the player chooses: `firstPerson`,
`doll`, `dollCorner` and `dollSize`. The mod reads them from `games.<game>` in the shared settings.

`has` proves that a folder is the game, so copies from any store are found. The mod itself comes from the archive that
`package.ps1` makes for the game. Every file in it needs `sona` in its path, which tells our files from everybody else's.

Some launchers run every version of a game in a folder of its own, with its own mods. `apart` says where their settings are and
which folders they mean, and the mod goes there as well.

## Build

You need Node.js 22.12 or newer, Rust 1.93 or newer, and the archives of the mods in `downloads`, from `package.ps1` or a release.
Another folder can be named with `ONESONA_DOWNLOADS`.

```sh
cd studio && npm install && npm run build
cd ../app && cargo build --release --features tauri/custom-protocol
```

The result is one file, `target/release/Onesona.exe`. It needs WebView2, which Windows 11 has and Windows 10 gets with Edge.

On Ubuntu, install the packages that [the release](../.github/workflows/release.yml) names. The mods are built on Windows, so take their
archives from there. This makes `Onesona.AppImage` beside them:

```sh
./package-linux.sh downloads
```

To work on the pages, run `npm run dev` in `studio` and `cargo run` in `app`. `SONA_HOME` names another folder than your own for
avatars, settings and records.
