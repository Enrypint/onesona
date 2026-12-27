//! Puts Sona avatars into Half-Life 2 and its episodes: as the hands that hold the weapons, or as somebody whom the player
//! meets. Everything happens in `sona-source`; here is what is special.
//!
//! [`GAME`] is all that other programs need: `GAME.characters()`, `GAME.build(...)` and `GAME.install(...)`. The front page of
//! `sona-source` shows how.

use sona_source::game::{Game, Names};

const APP: u32 = 220;
const SDK_SINGLEPLAYER: u32 = 243730;
const SDK_MULTIPLAYER: u32 = 243750;
const GARRYS_MOD: u32 = 4000;

pub const GAME: Game = Game {
    id: "half-life2",
    name: "Half-Life 2",
    app: APP,
    runs: &["hl2.exe", "hl2_win64.exe"],
    content: "hl2",
    // The episodes have newer versions of the same people, which know more animations.
    updates: &["ep2/ep2_pak.vpk", "episodic/ep1_pak.vpk"],
    // All of these write the same version of models.
    compilers: &[
        (APP, "bin/studiomdl.exe"),
        (APP, "bin/x64/studiomdl.exe"),
        (SDK_SINGLEPLAYER, "bin/studiomdl.exe"),
        (SDK_MULTIPLAYER, "bin/x64/studiomdl.exe"),
        (SDK_MULTIPLAYER, "bin/studiomdl.exe"),
        (GARRYS_MOD, "bin/win64/studiomdl.exe"),
        (GARRYS_MOD, "bin/studiomdl.exe"),
    ],
    compiler_help: "It is free: in Steam, open Library, choose Tools in the list above your games, and install \"Source SDK Base 2013 Singleplayer\". Garry's Mod has it, too.",
    compiler_app: Some(SDK_SINGLEPLAYER),
    max_bones: 127,
    shelf: "hl2/custom",
    names: Names::Free,
    characters: include_str!("../../characters.json"),
};
