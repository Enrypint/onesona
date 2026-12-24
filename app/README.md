# Onesona, the desktop program

One window that finds your games, puts Sona into them and dresses you.

| Page | What it does |
|---|---|
| Games | Finds supported games, installs the mod with everything it needs, repairs, updates and removes it |
| Avatars | Shows your avatars, wears one in every game, switches its clothes, opens it in the editor, and builds it for games that only load their own formats |
| Settings | The relay, options that all games share, the language |

The pages are Svelte code in [`../studio`](../studio), next to the editor that also runs as a website. The work is Rust.

| Folder | What it is |
|---|---|
| `installer` | The library that finds, installs, updates and removes. It has no window, and its tests use stand-in games. |
| `window` | The window and the commands that its pages call. |

## Rules it keeps

- An installation happens completely or not at all. Before the first change, the plan is written to `installed/<game>.json` in
  Sona's folder. If the computer goes off half way, the next start puts everything back.
- Files that Sona did not put there are never replaced without a yes, and removing gives them back.
- Mod loaders come from their authors over HTTPS. Their size and SHA-256 are in `installer/loaders.json`; anything else is
  thrown away. A download is never started by this program, only unpacked.
- The program runs without administrator rights. If Windows protects the folder of a game, Windows itself asks whether you may
  write into that one folder.
- It asks GitHub for a newer version only if you allow it, and it sends nothing else anywhere.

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

`has` proves that a folder is the game, so copies from any store are found. The mod itself comes from the archive that
`package.ps1` makes for the game. Every file in it needs `sona` in its path, which tells our files from everybody else's.

## Build

You need Node.js 22.12 or newer, Rust 1.91 or newer, and the archives of the mods in `downloads`, from `package.ps1` or a release.
Another folder can be named with `ONESONA_DOWNLOADS`.

```sh
cd studio && npm install && npm run build:app
cd ../app && cargo build --release --features tauri/custom-protocol
```

The result is one file, `target/release/Onesona.exe`. It needs WebView2, which Windows 11 has and Windows 10 gets with Edge.

To work on the pages, run `npm run dev` in `studio` and `cargo run` in `app`. `SONA_HOME` names another folder than your own for
avatars, settings and records.
