//! Who is connected, what they wear and who may know.
//!
//! Two players hear about each other only while each of them names the other, as players do who meet in a game. Whoever names a
//! stranger hears nothing, whether the stranger is connected or not.

use std::collections::{HashMap, HashSet};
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
    /// Every connected player with each player they name. Looking up a pair takes as long for a stranger who is connected as
    /// for one who is not.
    named: HashSet<[Key; 2]>,
    visits: u64,
    /// Messages that went out so far.
    pub sent: u64,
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

    /// Connects a player and returns the messages to send them. While another connection has the id, only one with the same
    /// secret takes it over.
    pub fn enter(&mut self, id: String, owner: Option<String>) -> Option<(Visit, mpsc::Receiver<Message>)> {
        let player = key(&id);
        if let Some(before) = self.players.get(&player) {
            if owner.is_none() || before.owner != owner {
                return None;
            }
            let farewell = CloseFrame { code: REPLACED, reason: "the same player connected again".into() };
            let _ = before.outbox.try_send(Message::Close(Some(farewell)));
            let number = before.visit;
            self.leave(Visit { player, number }, true);
        }
        let (outbox, news) = mpsc::channel(BACKLOG);
        self.visits += 1;
        let number = self.visits;
        self.players
            .insert(player, Player { id, visit: number, owner, package: None, outfit: None, watched: HashSet::new(), outbox });
        Some((Visit { player, number }, news))
    }

    /// `lost` means that the connection broke off, so the player may be back in a moment.
    pub fn leave(&mut self, visit: Visit, lost: bool) {
        if self.current(visit).is_some() {
            self.name(visit, HashSet::new(), lost);
            self.players.remove(&visit.player);
        }
    }

    /// The player, unless a newer connection has taken over.
    fn current(&mut self, visit: Visit) -> Option<&mut Player> {
        self.players.get_mut(&visit.player).filter(|player| player.visit == visit.number)
    }

    pub fn wear(&mut self, visit: Visit, outfit: Outfit) {
        let package = outfit.package.clone();
        let message = self.announce(visit, |player| FromRelay::Wears { player, outfit });
        if let Some(player) = self.current(visit) {
            player.package = package;
            player.outfit = message;
        }
    }

    pub fn react(&mut self, visit: Visit, trigger: Trigger, value: f32) {
        self.announce(visit, |player| FromRelay::Reacts { player, trigger, value });
    }

    /// The packages that players wear.
    pub fn worn(&self) -> HashSet<String> {
        self.players.values().filter_map(|player| player.package.clone()).collect()
    }

    /// Tells a player that the relay does not have what they wear.
    pub fn miss(&mut self, visit: Visit) {
        if let Some(player) = self.current(visit).map(|me| me.id.clone()) {
            self.send(&visit.player, &json(&FromRelay::Wears { player, outfit: Outfit::default() }));
        }
    }

    /// Takes a package off everyone.
    pub fn take_off(&mut self, package: &str) {
        let wearers = self.players.iter().filter(|(_, player)| player.package.as_deref() == Some(package));
        for visit in wearers.map(|(player, Player { visit, .. })| Visit { player: *player, number: *visit }).collect::<Vec<_>>() {
            self.wear(visit, Outfit::default());
            self.miss(visit);
        }
    }

    /// Replaces the list of players that this one names. Where both name each other now, both get the other's outfit. Where they
    /// no longer do, the other one hears a farewell.
    pub fn watch(&mut self, visit: Visit, watched: HashSet<Key>) {
        self.name(visit, watched, false);
    }

    fn name(&mut self, visit: Visit, watched: HashSet<Key>, lost: bool) {
        let Some(me) = self.current(visit) else { return };
        let player = visit.player;
        let before = mem::replace(&mut me.watched, watched.clone());
        let (farewell, outfit) = (json(&FromRelay::Left { player: me.id.clone(), lost }), me.outfit.clone());
        for old in before.difference(&watched) {
            self.named.remove(&[player, *old]);
            if self.named.contains(&[*old, player]) {
                self.send(old, &farewell);
            }
        }
        for new in watched.difference(&before) {
            self.named.insert([player, *new]);
            if self.named.contains(&[*new, player]) {
                let theirs = self.players.get(new).and_then(|new| new.outfit.clone());
                theirs.iter().for_each(|theirs| self.send(&player, theirs));
                outfit.iter().for_each(|mine| self.send(new, mine));
            }
        }
    }

    /// Sends a message about a player to everyone who names them and whom they name.
    fn announce(&mut self, visit: Visit, message: impl FnOnce(String) -> FromRelay) -> Option<Utf8Bytes> {
        let me = self.current(visit)?;
        let message = json(&message(me.id.clone()));
        let mut friends: Vec<Key> = me.watched.iter().copied().collect();
        friends.retain(|other| self.named.contains(&[*other, visit.player]));
        friends.iter().for_each(|friend| self.send(friend, &message));
        Some(message)
    }

    fn send(&mut self, to: &Key, message: &Utf8Bytes) {
        self.sent += 1;
        if let Some(player) = self.players.get_mut(to)
            && player.outbox.try_send(Message::Text(message.clone())).is_err()
        {
            // Closing the queue ends the connection. The player comes back and starts afresh.
            player.outbox = mpsc::channel(1).0;
        }
    }
}

fn json(message: &FromRelay) -> Utf8Bytes {
    serde_json::to_string(message).expect("messages are plain data").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A player with everything the relay sent them.
    struct Guest {
        name: &'static str,
        visit: Visit,
        news: mpsc::Receiver<Message>,
    }

    impl Guest {
        fn enter(presence: &mut Presence, name: &'static str) -> Self {
            let (visit, news) = presence.enter(name.into(), Some(format!("secret of {name}"))).unwrap();
            Self { name, visit, news }
        }

        fn names(&self, presence: &mut Presence, others: &[&str]) {
            presence.watch(self.visit, others.iter().map(|other| key(other)).collect());
        }

        fn wears(&self, presence: &mut Presence) {
            presence.wear(self.visit, outfit(self.name));
        }

        fn heard(&mut self) -> Vec<FromRelay> {
            let messages = std::iter::from_fn(|| self.news.try_recv().ok());
            messages.filter_map(|message| serde_json::from_str(message.to_text().ok()?).ok()).collect()
        }
    }

    /// Different for everybody.
    fn outfit(name: &str) -> Outfit {
        Outfit { scale: name.len() as f32, ..Outfit::default() }
    }

    fn wears(player: &str) -> FromRelay {
        FromRelay::Wears { player: player.into(), outfit: outfit(player) }
    }

    fn left(player: &str) -> FromRelay {
        FromRelay::Left { player: player.into(), lost: false }
    }

    #[test]
    fn whoever_names_a_stranger_hears_nothing() {
        let mut presence = Presence::default();
        let ann = Guest::enter(&mut presence, "ann");
        let mut spy = Guest::enter(&mut presence, "spy");
        ann.wears(&mut presence);
        spy.wears(&mut presence);
        spy.names(&mut presence, &["ann", "nobody"]);
        presence.react(ann.visit, Trigger::Damaged, 1.0);
        ann.wears(&mut presence);
        spy.names(&mut presence, &[]);
        spy.names(&mut presence, &["ann"]);
        presence.leave(ann.visit, false);
        assert_eq!(spy.heard(), []);
    }

    #[test]
    fn both_see_each_other_in_whatever_order_they_come() {
        // Each of the four steps can be the first, second, third or last.
        for order in
            (0..256).map(|n| [n & 3, n >> 2 & 3, n >> 4 & 3, n >> 6]).filter(|order| (0..4).all(|step| order.contains(&step)))
        {
            let mut presence = Presence::default();
            let mut ann = Guest::enter(&mut presence, "ann");
            let mut robin = Guest::enter(&mut presence, "robin");
            for step in order {
                match step {
                    0 => ann.wears(&mut presence),
                    1 => robin.wears(&mut presence),
                    2 => ann.names(&mut presence, &["robin"]),
                    _ => robin.names(&mut presence, &["ann"]),
                }
            }
            assert_eq!((ann.heard(), robin.heard()), (vec![wears("robin")], vec![wears("ann")]), "{order:?}");
        }
    }

    #[test]
    fn looking_away_is_like_leaving() {
        let farewell = |go: fn(&Guest, &mut Presence)| {
            let mut presence = Presence::default();
            let ann = Guest::enter(&mut presence, "ann");
            let mut robin = Guest::enter(&mut presence, "robin");
            ann.names(&mut presence, &["robin"]);
            robin.names(&mut presence, &["ann"]);
            ann.wears(&mut presence);
            go(&ann, &mut presence);
            ann.wears(&mut presence);
            presence.react(ann.visit, Trigger::Dying, 1.0);
            robin.heard()
        };
        let gone = farewell(|ann, presence| presence.leave(ann.visit, false));
        assert_eq!(gone, [wears("ann"), left("ann")]);
        assert_eq!(gone, farewell(|ann, presence| ann.names(presence, &["wren"])));
    }

    #[test]
    fn a_new_connection_starts_afresh() {
        let mut presence = Presence::default();
        let mut ann = Guest::enter(&mut presence, "ann");
        let mut robin = Guest::enter(&mut presence, "robin");
        for (guest, other) in [(&ann, "robin"), (&robin, "ann")] {
            guest.wears(&mut presence);
            guest.names(&mut presence, &[other]);
        }
        assert_eq!((ann.heard(), robin.heard()), (vec![wears("robin")], vec![wears("ann")]));

        // The old connection still seems alive. What it does afterwards changes nothing.
        let old = std::mem::replace(&mut ann, Guest::enter(&mut presence, "ann"));
        old.names(&mut presence, &["robin"]);
        old.wears(&mut presence);
        presence.leave(old.visit, false);
        assert_eq!(robin.heard(), [FromRelay::Left { player: "ann".into(), lost: true }]);
        ann.names(&mut presence, &["robin"]);
        assert_eq!((ann.heard(), robin.heard()), (vec![wears("robin")], vec![]));
        ann.wears(&mut presence);
        assert_eq!(robin.heard(), [wears("ann")]);
        assert_eq!(presence.named.len(), 2);
        presence.leave(ann.visit, false);
        presence.leave(robin.visit, false);
        assert!(presence.named.is_empty() && presence.players.is_empty());
    }
}
