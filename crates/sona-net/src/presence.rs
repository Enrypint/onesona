//! Who is connected, what they wear and who wants to know.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::mem;

use axum::extract::ws::Utf8Bytes;
use tokio::sync::mpsc;

use crate::MAX_WATCHED;

/// How many messages may wait for a player who reads slowly. Watching the longest list takes a quarter of it.
const BACKLOG: usize = 4 * MAX_WATCHED;

/// Hash of a player id: all of one size and cheap to copy, whatever a client calls itself.
pub type Key = [u8; 32];

#[derive(Default)]
pub struct Presence {
    players: HashMap<Key, Player>,
    /// Pairs of a watched player, connected or not, and the one who watches.
    watchers: BTreeSet<(Key, Key)>,
}

struct Player {
    /// The message that describes the outfit, once there is one.
    outfit: Option<Utf8Bytes>,
    watched: HashSet<Key>,
    outbox: mpsc::Sender<Utf8Bytes>,
}

pub fn key(player: &str) -> Key {
    blake3::hash(player.as_bytes()).into()
}

impl Presence {
    /// Connects a player and returns the messages to send them, or nothing while another connection holds the id.
    pub fn enter(&mut self, player: Key) -> Option<mpsc::Receiver<Utf8Bytes>> {
        let Entry::Vacant(place) = self.players.entry(player) else { return None };
        let (outbox, news) = mpsc::channel(BACKLOG);
        place.insert(Player { outfit: None, watched: HashSet::new(), outbox });
        Some(news)
    }

    pub fn leave(&mut self, player: Key, farewell: Utf8Bytes) {
        self.announce(player, farewell);
        for watched in self.players.remove(&player).into_iter().flat_map(|player| player.watched) {
            self.watchers.remove(&(watched, player));
        }
    }

    pub fn wear(&mut self, player: Key, outfit: Utf8Bytes) {
        if let Some(player) = self.players.get_mut(&player) {
            player.outfit = Some(outfit.clone());
        }
        self.announce(player, outfit);
    }

    /// Sends a message to everyone who watches the player.
    pub fn announce(&mut self, player: Key, message: Utf8Bytes) {
        for (_, watcher) in self.watchers.range((player, [0; 32])..=(player, [u8::MAX; 32])) {
            send(&mut self.players, watcher, &message);
        }
    }

    /// Replaces the list of players that `watcher` hears about and describes the new ones.
    pub fn watch(&mut self, watcher: Key, watched: HashSet<Key>) {
        let Some(player) = self.players.get_mut(&watcher) else { return };
        let before = mem::replace(&mut player.watched, watched.clone());
        for old in before.difference(&watched) {
            self.watchers.remove(&(*old, watcher));
        }
        for new in watched.difference(&before) {
            self.watchers.insert((*new, watcher));
            if let Some(outfit) = self.players.get(new).and_then(|player| player.outfit.clone()) {
                send(&mut self.players, &watcher, &outfit);
            }
        }
    }
}

fn send(players: &mut HashMap<Key, Player>, to: &Key, message: &Utf8Bytes) {
    if let Some(player) = players.get_mut(to)
        && player.outbox.try_send(message.clone()).is_err()
    {
        // Closing the queue ends the connection. The player comes back and starts afresh.
        player.outbox = mpsc::channel(1).0;
    }
}
