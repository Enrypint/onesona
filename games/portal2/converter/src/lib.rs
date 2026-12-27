//! Puts Sona avatars on the characters of Portal 2. Everything happens in `sona-source`; here is what is special.
//!
//! [`GAME`] is all that other programs need: `GAME.characters()`, `GAME.build(...)` and `GAME.install(...)`. The front page of
//! `sona-source` shows how.

use sona_source::game::{Game, Names};

const APP: u32 = 620;

pub const GAME: Game = Game {
    id: "portal2",
    name: "Portal 2",
    app: APP,
    runs: &["portal2.exe"],
    content: "portal2",
    updates: &["portal2_dlc2", "portal2_dlc1"],
    compilers: &[(APP, "bin/studiomdl.exe")],
    compiler_help: "It is free for owners of the game: in Steam, open Library, choose Tools in the list above your games, and install \"Portal 2 Authoring Tools - Beta\".",
    compiler_app: Some(629),
    max_bones: 127,
    // The game loads its additions by number and has two of its own.
    shelf: "portal2_dlc3",
    names: Names::Numbered,
    characters: include_str!("../../characters.json"),
};
