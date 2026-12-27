//! What players and the relay say to each other: JSON messages over a WebSocket, one connection per player.
//!
//! Packages travel separately over HTTP, as `PUT` and `GET /packages/<hash>`, where the hash is the BLAKE3 of the
//! `.sona` file in lowercase hex.

use serde::{Deserialize, Serialize};

use crate::manifest::Trigger;

pub const MAX_PACKAGE_BYTES: usize = 32 << 20;

/// What a player looks like right now.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Outfit {
    /// Hash of the package, or none for the game's own character.
    pub package: Option<String>,
    pub toggles: Vec<bool>,
    pub scale: f32,
    /// What the player is right now, such as asleep or on fire. Whoever meets them later sees that too.
    pub states: Vec<Trigger>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FromPlayer {
    /// Always the first message. Player names are hashed together with the game.
    Join {
        player: String,
    },
    /// Names the players who are here. The relay tells two players about each other only while both name the other. Replaces the
    /// previous list.
    Watch {
        players: Vec<String>,
    },
    Wear(Outfit),
    /// Something that is over at once, such as a hit. What lasts belongs to the outfit.
    React {
        trigger: Trigger,
        value: f32,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FromRelay {
    /// Sent when such a player changes, and once when both name each other. Under the player's own name it says that the relay
    /// does not have the package they wear.
    Wears {
        player: String,
        outfit: Outfit,
    },
    Reacts {
        player: String,
        trigger: Trigger,
        value: f32,
    },
    Left {
        player: String,
        /// Their connection broke off, so they may be back in a moment.
        lost: bool,
    },
}
