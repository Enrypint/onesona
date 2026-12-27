//! Puts the hands of Sona avatars on the weapons of Black Mesa. Everything happens in `sona-source`; here is what is special.
//!
//! [`GAME`] is all that other programs need: `GAME.characters()`, `GAME.build(...)` and `GAME.install(...)`. The front page of
//! `sona-source` shows how.

use sona_source::game::{Game, Names};

const APP: u32 = 362890;

pub const GAME: Game = Game {
    id: "black-mesa",
    name: "Black Mesa",
    app: APP,
    runs: &["bms.exe"],
    content: "bms",
    updates: &[],
    compilers: &[(APP, "bin/studiomdl.exe")],
    compiler_help: "It belongs to the game. Let Steam check the game's files: Properties, Installed Files, Verify integrity.",
    compiler_app: None,
    max_bones: 127,
    shelf: "bms/custom",
    names: Names::Free,
    characters: include_str!("../../characters.json"),
};
