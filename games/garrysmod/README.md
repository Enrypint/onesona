# Sona for Garry's Mod

Wear any Sona avatar as your player model, with its own hands in first person, and spawn it as a ragdoll or an NPC.

The game only accepts its own model format, so Sona converts your avatars in the background while you play: first the one you
wear, then all others. Each takes from a few seconds to a minute, once per set of options.

## Install

1. Unpack `onesona-garrysmod` from [the archive with all mods](https://github.com/Enrypint/onesona/releases/latest/download/Onesona_mods_for_manual_install.zip) into the `GarrysMod` folder.
2. Start the game as usual, not its 32-bit version. You can only wear your own avatar in the 64-bit game on Windows, because
   others cannot convert it. Everybody sees the avatars of other players.
3. Put `.sona` files into Sona's avatars folder. The window shows where it is.

A server needs only `garrysmod/addons/sona`. `garrysmod/lua/bin/gmcl_sona_win64.dll` converts avatars for the player.

## Use

- Hold C and open **Sona**, or type `sona` in the console. Choose an avatar to wear it. While it is being converted, you can close
  the window: the game tells you when it is ready. An hourglass marks avatars that still have to be converted.
- Hold J for the toggle wheel, point at a toggle and let go. A click switches it and keeps the wheel open for more, and a short
  press of J keeps it open without holding. **Reactions** plays what your avatar does when it is hit or dies. The key can be
  changed in the options.
- **Third person** in the window, or `sona_thirdperson 1` in the console, shows you from behind. Only in Sandbox and gamemodes made
  from it.
- Your avatar's mouth moves when you use the game's voice chat.
- A doll in the top left corner of the screen shows your avatar doing what you do. The options have its corner and size.
- The **Sona** tab of the spawn menu has all avatars as ragdolls, as friendly and as hostile NPCs.

When an avatar or an option changes, you wear the version from before until the new one is ready.

## Playing with others

Others get the finished model from a [relay](../../docs/multiplayer.md), usually onesona.app. Only avatars that you wear or spawn
go there. The game's host picks the relay for everyone: in a game of your own it is the one from Sona's settings, and the owner
of a dedicated server can set `sona_relay "https://relay.example.com"` in `server.cfg`, or `""` for none. The game refuses
addresses inside a private network unless the server runs with `-allowlocalhttp`.

Your avatar goes there once another player is on the server. Private avatars never do, and with the choice "friends with a code"
none does, because a server shows a model to everybody or to nobody.

Without a relay, others see the default model on you, and error signs instead of your NPCs and ragdolls.

## How it works

| Folder | What it is |
|---|---|
| `converter` | A module for the game, written in Rust. It stands the avatar in the game's rest pose, writes the sources of a model, runs the game's own `studiomdl.exe` and packs a `.gma`. |
| `addon` | The Lua side: mounts the `.gma` while the game runs, dresses players, NPCs and ragdolls, and draws the menus. |

Models, textures and springs are written by [`games/source`](../source), which other games share.

A build goes to `garrysmod/data/sona/built`, and next to it a packed copy for the relay. When you enter a game, Sona deletes the
builds that no avatar needs with the current options. If the compiler fails, its sources and logs stay in
`garrysmod/data/sona/work`.

## Build

```sh
cargo build --release -p sona-garrysmod
```

The result is `target/release/gmcl_sona_win64.dll`.

## Test

`cargo test -p sona-garrysmod` converts the sample avatar and checks every file that the game's compiler would read.

The rest needs the game's files. The dedicated server is free and needs no account. In PowerShell, with
[SteamCMD](https://developer.valvesoftware.com/wiki/SteamCMD):

```powershell
$server = "C:\gmod-server"
steamcmd +force_install_dir $server +login anonymous +app_update 4020 validate +quit
Test-Path $server\bin\win64\studiomdl.exe, $server\bin\studiomdl.exe     # one of them has to be there
$env:SONA_GARRYSMOD = $server
cargo test -p sona-garrysmod -- --ignored
Copy-Item -Recurse games\garrysmod\addon $server\garrysmod\addons\sona
Copy-Item games\garrysmod\converter\tests\server_check.lua $server\garrysmod\lua\autorun\server\
& $server\srcds.exe -console -game garrysmod -insecure -condebug +sv_hibernate_think 1 +maxplayers 2 +map gm_flatgrass
Select-String "\[sona\]|Error" $server\garrysmod\console.log
```

The server closes itself after about 15 seconds. It shows no pictures, so textures, springs, faces and menus still have to be
checked in the game.

## Known limits

- An avatar can have 32 materials, 30 switchable parts and about 10,000 vertices moved by shapes.
- Ears and tails do not collide with the body.
- All avatars move like the game's male characters.
- Empty hands of an avatar with narrow shoulders and wide clothes sink into them. Holding the arms further out would turn
  weapons away from where they shoot.
- The hit boxes of small avatars stand too low while they crouch.
- The camera and the space a player takes up stay those of the game's characters, whatever the avatar's size.
- Nothing in the game reports sleep, so reactions to it never play.
- Changing the model for others can take as long as downloading it.
