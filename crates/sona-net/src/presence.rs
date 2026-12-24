//! Who is connected, what they wear and who wants to know.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::mem;

use axum::extract::ws::{CloseFrame, Message, Utf8Bytes};
use sona::Trigger;
use sona::protocol::{FromRelay, Outfit};
use tokio::sync::mpsc;

use crate::{MAX_WATCHED, REPLACED};

/// How many messages may wait for a player who reads slowly. Watching the longest list takes a quarter of it.
const BACKLOG: usize = 4 * MAX_WATCHED;

/// Hash of a player id: all of one size and cheap to copy, whatever a client calls itself.
pub type Key = [u8; 32];

#[derive(Default)]
pub struct Presence {
    players: HashMap<Key, Player>,
    /// Pairs of a watched player, connected or not, and the one who watches.
    watchers: BTreeSet<(Key, Key)>,
    visits: u64,
}

struct Player {
    id: String,
    /// Tells this connection from an earlier one of the same player.
    visit: u64,
    /// Hash of the secret they came with.
    owner: Option<String>,
    package: Option<String>,
    /// The message that describes the outfit, once there is one.
    outfit: Option<Utf8Bytes>,
    watched: HashSet<Key>,
    outbox: mpsc::Sender<Message>,
}

/// One connection of a player.
#[derive(Clone, Copy)]
pub struct Visit {
    pub player: Key,
    number: u64,
}

pub fn key(player: &str) -> Key {
    blake3::hash(player.as_bytes()).into()
}

impl Presence {
    pub fn len(&self) -> usize {
        self.players.len()
    }

    /// Connects a player and returns the messages to send them. While another connection has the id, only a newer one with the
    /// same secret gets it.
    pub fn enter(&mut self, id: String, owner: Option<String>) -> Option<(Visit, mpsc::Receiver<Message>)> {
        let player = key(&id);
        if let Some(before) = self.players.get(&player) {
            if owner.is_none() || before.owner != owner {
                return None;
            }
            let farewell = CloseFrame { code: REPLACED, reason: "the same player connected again".into() };
            let _ = before.outbox.try_send(Message::Close(Some(farewell)));
            self.remove(player);
        }
        let (outbox, news) = mpsc::channel(BACKLOG);
        self.visits += 1;
        let number = self.visits;
        self.players
            .insert(player, Player { id, visit: number, owner, package: None, outfit: None, watched: HashSet::new(), outbox });
        Some((Visit { player, number }, news))
    }

    pub fn leave(&mut self, visit: Visit) {
        if self.players.get(&visit.player).is_some_and(|player| player.visit == visit.number) {
            self.announce(visit.player, |player| FromRelay::Left { player });
            self.remove(visit.player);
        }
    }

    fn remove(&mut self, player: Key) {
        for watched in self.players.remove(&player).into_iter().flat_map(|player| player.watched) {
            self.watchers.remove(&(watched, player));
        }
    }

    pub fn wear(&mut self, player: Key, outfit: Outfit) {
        let package = outfit.package.clone();
        let message = self.announce(player, |player| FromRelay::Wears { player, outfit });
        if let Some(player) = self.players.get_mut(&player) {
            player.package = package;
            player.outfit = message;
        }
    }

    pub fn react(&mut self, player: Key, trigger: Trigger, value: f32) {
        self.announce(player, |player| FromRelay::Reacts { player, trigger, value });
    }

    /// The packages that players wear.
    pub fn worn(&self) -> HashSet<String> {
        self.players.values().filter_map(|player| player.package.clone()).collect()
    }

    /// Takes a package off everyone.
    pub fn take_off(&mut self, package: &str) {
        let wearers = self.players.iter().filter(|(_, player)| player.package.as_deref() == Some(package));
        for player in wearers.map(|(player, _)| *player).collect::<Vec<_>>() {
            self.wear(player, Outfit::default());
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

    /// Sends a message about a player to everyone who watches them.
    fn announce(&mut self, player: Key, message: impl FnOnce(String) -> FromRelay) -> Option<Utf8Bytes> {
        let message = message(self.players.get(&player)?.id.clone());
        let message = Utf8Bytes::from(serde_json::to_string(&message).expect("messages are plain data"));
        for (_, watcher) in self.watchers.range((player, [0; 32])..=(player, [u8::MAX; 32])) {
            send(&mut self.players, watcher, &message);
        }
        Some(message)
    }
}

fn send(players: &mut HashMap<Key, Player>, to: &Key, message: &Utf8Bytes) {
    if let Some(player) = players.get_mut(to)
        && player.outbox.try_send(Message::Text(message.clone())).is_err()
    {
        // Closing the queue ends the connection. The player comes back and starts afresh.
        player.outbox = mpsc::channel(1).0;
    }
}
