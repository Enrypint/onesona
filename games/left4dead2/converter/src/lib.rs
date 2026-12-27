//! Puts Sona avatars on the survivors of Left 4 Dead 2. Everything happens in `sona-source`; here is what is special.
//!
//! [`GAME`] is all that other programs need: `GAME.characters()`, `GAME.build(...)` and `GAME.install(...)`. The front page of
//! `sona-source` shows how.

use sona_source::game::{Game, Names};

const APP: u32 = 550;

pub const GAME: Game = Game {
    id: "left4dead2",
    name: "Left 4 Dead 2",
    app: APP,
    runs: &["left4dead2.exe"],
    content: "left4dead2",
    updates: &[],
    compilers: &[(APP, "bin/studiomdl.exe")],
    compiler_help: "It is free: in Steam, open Library, choose Tools in the list above your games, and install \"Left 4 Dead 2 Authoring Tools\".",
    compiler_app: Some(563),
    // The compiler's message says 128, but it accepts one less.
    max_bones: 127,
    shelf: "left4dead2/addons",
    names: Names::Free,
    characters: include_str!("../../characters.json"),
};
