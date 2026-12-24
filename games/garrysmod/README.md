# Sona for Garry's Mod

Wear any Sona avatar as your player model, with its own hands in first person, and spawn it as a ragdoll or an NPC.

The game only accepts its own model format, so Sona converts the avatar while you play. That takes from a few seconds to a
minute and happens once per avatar and set of options.

## Install

1. Unpack the [download](https://github.com/Enrypint/onesona/releases) for Garry's Mod into the `GarrysMod` folder.
2. Start the game as usual, not its 32-bit version. You can only wear your own avatar in the 64-bit game on Windows, because
   others cannot convert it. Everybody sees the avatars of other players.
3. Put `.sona` files into Sona's avatars folder. The window shows where it is.

A server needs only `garrysmod/addons/sona`. `garrysmod/lua/bin/gmcl_sona_win64.dll` converts avatars for the player.

## Use

- Hold C and open **Sona**, or type `sona` in the console. Choose an avatar to wear it.
- Hold J for the toggle wheel, point at a toggle and let go. The key can be changed in the options, and the mouse wheel turns
  the page when there are more than ten.
- A doll in the top left corner of the screen shows your avatar doing what you do. The options have its corner and size.
- The **Sona** tab of the spawn menu has a ragdoll and two NPCs of every avatar.

When an avatar changes in the avatars folder, it is converted again and you keep wearing it.

## Playing with others

Others get the finished model from a [relay](../../docs/multiplayer.md). In a game you host, set its address in the options. On a
dedicated server its owner sets `sona_relay "https://relay.example.com"` in `server.cfg`. The game refuses addresses inside a
private network unless the server runs with `-allowlocalhttp`.

Without a relay, others see the default model on you, and error signs instead of your NPCs and ragdolls.

## How it works

| Folder | What it is |
|---|---|
| `converter` | A module for the game, written in Rust. It stands the avatar in the game's rest pose, writes the sources of a model, runs the game's own `studiomdl.exe` and packs a `.gma`. |
| `addon` | The Lua side: mounts the `.gma` while the game runs, dresses players, NPCs and ragdolls, and draws the menus. |

Models, textures and springs are written by [`games/source`](../source), which other games share.

A build goes to `garrysmod/data/sona/built`. If the compiler fails, its sources and logs stay in `garrysmod/data/sona/work`.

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
