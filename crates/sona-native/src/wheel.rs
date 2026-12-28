//! The toggle wheel, so that it looks and works the same in every game: a thin ring around the avatar with one arc per toggle.
//! A solid arc means on, a line means off. A mod dims the game, puts the avatar inside and the names outside.
//!
//! Holding the key, pointing and letting go switches one thing. Clicks switch as many as the player likes, and a short press keeps
//! the wheel open without holding the key.

use std::collections::BTreeSet;
use std::f32::consts::TAU;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sona::Manifest;
use sona::manifest::Tier;

/// As many names as can be read around the ring.
const PLACES: usize = 10;
/// Whoever lets go sooner wants the wheel to stay.
const TAP: Duration = Duration::from_millis(250);

/// Everything is measured from the middle; 1 is the edge of the picture.
const RING: f32 = 0.68;
/// Half the thickness of an arc.
const ON: f32 = 0.017;
const OFF: f32 = 0.0045;
const CHOSEN: f32 = 0.030;
/// The chosen arc moves outward, and is hollow when its toggle is off.
const LIFT: f32 = 0.026;
const WALL: f32 = 0.0055;
const GAP: f32 = 0.045;
/// Closer to the middle nothing is chosen, so letting go there changes nothing.
const REST: f32 = 0.22;
/// That draw at the same time.
const MOST_THREADS: usize = 8;

/// Draws `count` white arcs clockwise from the top as RGBA. `on` has a bit for every toggle that is on. The picture takes the place
/// of the last one in `pixels`, because new memory costs more time than the drawing.
pub fn draw(pixels: &mut Vec<u8>, size: u32, count: u32, chosen: Option<u32>, on: u64) {
    let pixel = 2.0 / size as f32;
    let step = TAU / count.max(1) as f32;
    let opacity = |x: f32, y: f32| {
        // Most pixels are not near the ring, and `hypot` takes many times longer.
        let radius = (x * x + y * y).sqrt();
        if (radius - RING).abs() > LIFT + CHOSEN + pixel {
            return 0.0;
        }
        let turn = x.atan2(-y) / step;
        let segment = (turn.round() as i32).rem_euclid(count.max(1) as i32) as u32;
        let off_middle = (turn - turn.round()).abs() * step;
        // A single toggle fills the whole ring and has no ends.
        let end = if count > 1 { radius * (off_middle - step / 2.0).sin() + GAP } else { -1.0 };
        let is_on = on >> segment & 1 != 0;
        let arc = |ring: f32, half: f32| rounded((radius - ring).abs() - half, end, half);
        let (distance, strength) = match (chosen == Some(segment), is_on) {
            (true, true) => (arc(RING + LIFT, CHOSEN), 1.0),
            (true, false) => (arc(RING + LIFT, CHOSEN).max(-arc(RING + LIFT, CHOSEN) - 2.0 * WALL), 1.0),
            (false, true) => (arc(RING, ON), 0.92),
            (false, false) => (arc(RING, OFF), 0.55),
        };
        strength * (0.5 - distance / pixel).clamp(0.0, 1.0)
    };
    let center = |i: usize| (i as f32 + 0.5) * pixel - 1.0;
    let row = size as usize * 4;
    pixels.resize(row * size as usize, 255);
    // The game waits for the picture whenever the mouse comes to another arc.
    let threads = thread::available_parallelism().map_or(1, |threads| threads.get().min(MOST_THREADS));
    let rows = (size as usize).div_ceil(threads).max(1);
    let paint = |(part, above): (&mut [u8], usize)| {
        for (y, line) in part.chunks_exact_mut(row).enumerate() {
            for (x, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                pixel[3] = (opacity(center(x), center(above + y)) * 255.0).round() as u8;
            }
        }
    };
    thread::scope(|scope| {
        let parts = pixels.chunks_mut((rows * row).max(1)).zip((0..).step_by(rows));
        parts.for_each(|part| drop(scope.spawn(|| paint(part))));
    });
}

/// The toggle at a point, measured from the middle of the wheel.
pub fn toggle_at(count: u32, x: f32, y: f32) -> Option<u32> {
    (count > 0 && x.hypot(y) > REST).then(|| nearest(count, x, y))
}

fn nearest(count: u32, x: f32, y: f32) -> u32 {
    let count = count.max(1);
    (x.atan2(-y).rem_euclid(TAU) / TAU * count as f32).round() as u32 % count
}

/// Distance to a shape that lies inside both edges, with corners rounded by `radius`.
fn rounded(a: f32, b: f32, radius: f32) -> f32 {
    let (a, b) = (a + radius, b + radius);
    a.max(0.0).hypot(b.max(0.0)) + a.max(b).min(0.0) - radius
}

/// One thing that the player can do with the worn avatar. The numbers are places in its manifest.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Toggle(usize),
    /// Shows what the avatar does when something happens, without waiting for it.
    Reaction(usize),
    /// Toggles that take each other's place.
    Group(String, Vec<Entry>),
    Reactions(Vec<Entry>),
}

/// Everything that `manifest` offers. Groups open one by one only if the wheel would be too full.
pub fn entries(manifest: &Manifest) -> Vec<Entry> {
    let mut known = BTreeSet::new();
    let reactions = manifest.reactions.values().enumerate();
    let reactions: Vec<Entry> = reactions
        .filter(|(_, reaction)| known.insert((reaction.on as u32, reaction.tier == Some(Tier::Small))))
        .map(|(i, _)| Entry::Reaction(i))
        .collect();
    let is_full = manifest.toggles.len() + reactions.len().min(1) > PLACES;
    let mut entries = Vec::new();
    for (i, toggle) in manifest.toggles.values().enumerate() {
        let group = &toggle.look.group;
        let same = manifest.toggles.values().filter(|other| other.look.group == *group).count();
        if !is_full || group.is_empty() || same < 2 {
            entries.push(Entry::Toggle(i));
            continue;
        }
        let known = entries.iter_mut().find_map(|entry| match entry {
            Entry::Group(name, members) if name == group => Some(members),
            _ => None,
        });
        match known {
            Some(members) => members.push(Entry::Toggle(i)),
            None => entries.push(Entry::Group(group.clone(), vec![Entry::Toggle(i)])),
        }
    }
    if !reactions.is_empty() {
        entries.push(Entry::Reactions(reactions));
    }
    entries
}

/// What an avatar wears and plays at the moment.
pub struct Now<'a> {
    pub manifest: &'a Manifest,
    pub toggles: Vec<bool>,
    /// Bit set of the states that the player started.
    pub played: u32,
}

impl Now<'_> {
    pub fn describe(&self, entry: &Entry) -> Value {
        let inside = |entries: &[Entry]| entries.iter().map(|entry| self.describe(entry)).collect::<Vec<_>>();
        match entry {
            Entry::Toggle(i) => json!({ "kind": "toggle", "name": self.name(entry), "on": self.toggles[*i] }),
            Entry::Reaction(_) => json!({ "kind": "reaction", "name": self.name(entry), "on": self.is_on(entry) }),
            Entry::Group(name, entries) => json!({ "kind": "group", "name": name, "entries": inside(entries) }),
            Entry::Reactions(entries) => json!({ "kind": "reactions", "entries": inside(entries) }),
        }
    }

    fn name<'a>(&'a self, entry: &'a Entry) -> &'a str {
        let name = match entry {
            Entry::Toggle(i) => self.manifest.toggles.get_index(*i).map(|(name, _)| name),
            Entry::Reaction(i) => self.manifest.reactions.get_index(*i).map(|(name, _)| name),
            Entry::Group(name, _) => Some(name),
            Entry::Reactions(_) => None,
        };
        name.map_or("", String::as_str)
    }

    fn is_on(&self, entry: &Entry) -> bool {
        match entry {
            Entry::Toggle(i) => self.toggles[*i],
            Entry::Reaction(i) => self.played >> self.manifest.reactions[*i].on as u32 & 1 != 0,
            _ => false,
        }
    }
}

/// An open wheel.
pub struct Wheel {
    entries: Vec<Entry>,
    /// The entries that the player went into.
    path: Vec<usize>,
    page: usize,
    pub chosen: Option<u32>,
    opened: Instant,
    /// The player clicked, so that letting go only closes the wheel.
    acted: bool,
    /// The player clicked on the chosen place and has not pointed at another one since. They want to see what came of it, not what
    /// the next click would do.
    pub done: bool,
    /// The wheel stays without the key.
    stays: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Back,
    More,
    Entry(Entry),
}

impl Wheel {
    /// None if there is nothing to choose.
    pub fn open(manifest: &Manifest) -> Option<Self> {
        let entries = entries(manifest);
        (!entries.is_empty()).then(|| Self {
            entries,
            path: Vec::new(),
            page: 0,
            chosen: None,
            opened: Instant::now(),
            acted: false,
            done: false,
            stays: false,
        })
    }

    fn level(&self) -> &[Entry] {
        self.path.iter().fold(&self.entries, |entries, &i| match &entries[i] {
            Entry::Group(_, inside) | Entry::Reactions(inside) => inside,
            _ => entries,
        })
    }

    /// How many entries fit next to the ways back and on.
    fn room(&self) -> usize {
        let room = PLACES - self.path.len().min(1);
        if self.level().len() > room { room - 1 } else { room }
    }

    fn pages(&self) -> usize {
        self.level().len().div_ceil(self.room())
    }

    /// Everything on the ring, clockwise from the top.
    pub fn places(&self) -> Vec<Place> {
        let shown = self.level().iter().skip(self.page * self.room()).take(self.room()).cloned().map(Place::Entry);
        let back = (!self.path.is_empty()).then_some(Place::Back);
        back.into_iter().chain(shown).chain((self.pages() > 1).then_some(Place::More)).collect()
    }

    pub fn point(&mut self, x: f32, y: f32) {
        let chosen = toggle_at(self.places().len() as u32, x, y);
        self.done &= chosen == self.chosen;
        self.chosen = chosen;
    }

    pub fn chosen(&self) -> Option<Place> {
        self.places().into_iter().nth(self.chosen? as usize)
    }

    /// Goes where the chosen place leads, or returns what is to be switched or played.
    pub fn press(&mut self) -> Option<Entry> {
        self.acted = true;
        match self.chosen()? {
            Place::Back => _ = self.back(),
            Place::More => self.turn(1),
            Place::Entry(entry @ (Entry::Toggle(_) | Entry::Reaction(_))) => {
                self.done = true;
                return Some(entry);
            }
            Place::Entry(entry) => {
                self.path.extend(self.level().iter().position(|other| *other == entry));
                (self.page, self.chosen) = (0, None);
            }
        }
        None
    }

    /// Returns false when there is nothing to go back to.
    pub fn back(&mut self) -> bool {
        self.acted = true;
        let Some(from) = self.path.pop() else { return false };
        self.page = from / self.room();
        self.chosen = None;
        true
    }

    pub fn turn(&mut self, pages: i32) {
        self.page = (self.page as i32 + pages).rem_euclid(self.pages() as i32) as usize;
        self.done = false;
    }

    /// The player let go of the key. Returns whether the wheel stays open, and what is to be switched or played.
    pub fn release(&mut self) -> (bool, Option<Entry>) {
        if self.stays || (self.chosen.is_none() && !self.acted && self.opened.elapsed() < TAP) {
            self.stays = true;
            return (true, None);
        }
        if self.acted || self.chosen.is_none() {
            return (false, None);
        }
        // Whoever lets go on a way to somewhere else wants to go there.
        let entry = self.press();
        self.stays = entry.is_none();
        (self.stays, entry)
    }

    pub fn view(&self, now: &Now) -> Value {
        let places = self.places();
        let describe = |place: &Place| match place {
            Place::Back => json!({ "kind": "back" }),
            Place::More => json!({ "kind": "more" }),
            Place::Entry(entry) => {
                let mut place = now.describe(entry);
                place.as_object_mut().into_iter().for_each(|place| _ = place.shift_remove("entries"));
                place
            }
        };
        let inside = self.path.iter().fold((&self.entries, None), |(entries, _), &i| match &entries[i] {
            Entry::Group(_, inside) | Entry::Reactions(inside) => (inside, Some(&entries[i])),
            _ => (entries, None),
        });
        let effect = match self.chosen() {
            None => "none",
            Some(Place::Back) => "back",
            Some(Place::More) => "more",
            Some(Place::Entry(Entry::Group(..) | Entry::Reactions(_))) => "open",
            Some(Place::Entry(entry @ Entry::Reaction(_))) if !now.is_on(&entry) => "play",
            Some(Place::Entry(entry)) if now.is_on(&entry) => "off",
            Some(_) => "on",
        };
        let title = inside.1.map(|entry| match entry {
            Entry::Reactions(_) => json!({ "kind": "reactions" }),
            entry => json!({ "kind": "group", "name": now.name(entry) }),
        });
        json!({
            "title": title,
            "page": self.page + 1,
            "pages": self.pages(),
            "places": places.iter().map(describe).collect::<Vec<_>>(),
            "chosen": self.chosen.map_or(-1, |place| place as i32),
            "effect": effect,
            "held": !self.stays,
            "acted": self.acted,
        })
    }

    pub fn draw(&self, now: &Now, pixels: &mut Vec<u8>, size: u32) {
        let places = self.places();
        let is_on = |place: &Place| matches!(place, Place::Entry(entry) if now.is_on(entry));
        let on = places.iter().enumerate().fold(0, |bits, (i, place)| bits | u64::from(is_on(place)) << i);
        draw(pixels, size, places.len() as u32, self.chosen, on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `groups` has the size of every group, and `plain` toggles have none.
    fn manifest(plain: usize, groups: &[usize], reactions: &[(&str, &str)]) -> Manifest {
        let plain = (0..plain).map(|i| (format!("Toggle {i}"), json!({})));
        let grouped = groups.iter().enumerate().flat_map(|(group, size)| {
            (0..*size).map(move |i| (format!("Face {group}.{i}"), json!({ "group": format!("Group {group}") })))
        });
        let toggles: serde_json::Map<_, _> = plain.chain(grouped).collect();
        let reactions: serde_json::Map<_, _> =
            reactions.iter().map(|(name, on)| (name.to_string(), json!({ "on": on }))).collect();
        serde_json::from_value(json!({ "toggles": toggles, "reactions": reactions })).unwrap()
    }

    fn choose(wheel: &mut Wheel, wanted: impl Fn(&Place) -> bool) {
        wheel.chosen = wheel.places().iter().position(wanted).map(|place| place as u32);
        assert!(wheel.chosen.is_some(), "not among {:?}", wheel.places());
    }

    #[test]
    fn a_full_wheel_folds_its_groups_and_turns_pages() {
        let few = manifest(3, &[3], &[("Ouch", "damaged"), ("Ouch again", "damaged"), ("Asleep", "sleeping")]);
        let few = entries(&few);
        assert_eq!(few.len(), 7, "everything fits, and the same event is there once: {few:?}");
        assert!(matches!(&few[6], Entry::Reactions(reactions) if *reactions == [Entry::Reaction(0), Entry::Reaction(2)]));

        let many = manifest(14, &[5, 1], &[]);
        let mut wheel = Wheel::open(&many).unwrap();
        assert_eq!((wheel.entries.len(), wheel.pages(), wheel.places().len()), (16, 2, 10));
        assert!(matches!(&wheel.entries[14], Entry::Group(name, members) if name == "Group 0" && members.len() == 5));
        choose(&mut wheel, |place| *place == Place::More);
        assert_eq!(wheel.press(), None);
        choose(&mut wheel, |place| matches!(place, Place::Entry(Entry::Group(..))));
        assert_eq!(wheel.press(), None);
        assert_eq!((wheel.places().len(), &wheel.places()[0]), (6, &Place::Back));
        choose(&mut wheel, |place| *place == Place::Entry(Entry::Toggle(16)));
        assert_eq!(wheel.press(), Some(Entry::Toggle(16)));
        assert!(wheel.back());
        assert_eq!(wheel.page, 1, "back where the group is");
        assert!(!wheel.back());
        assert!(Wheel::open(&manifest(0, &[], &[])).is_none());
    }

    #[test]
    fn letting_go_switches_one_thing_and_clicks_switch_many() {
        let manifest = manifest(4, &[], &[("Ouch", "damaged")]);
        let open = || Wheel { opened: Instant::now() - TAP * 2, ..Wheel::open(&manifest).unwrap() };
        let toggle = |i| Some(Entry::Toggle(i));

        let mut held = open();
        held.point(0.9, 0.0);
        let pointed = held.chosen.unwrap() as usize;
        assert_eq!(held.release(), (false, toggle(pointed)));

        let mut clicked = open();
        clicked.chosen = Some(2);
        assert_eq!(clicked.press(), toggle(2));
        clicked.chosen = Some(3);
        assert_eq!(clicked.release(), (false, None), "the last click was the last wish");

        assert_eq!(open().release(), (false, None), "nothing was pointed at");
        let mut tapped = Wheel::open(&manifest).unwrap();
        assert_eq!(tapped.release(), (true, None));
        tapped.chosen = Some(1);
        assert_eq!((tapped.press(), tapped.release()), (toggle(1), (true, None)));

        let mut entered = open();
        entered.chosen = Some(4);
        assert_eq!(entered.release(), (true, None), "the reactions open, and there is no key to hold any more");
        assert_eq!(entered.places(), [Place::Back, Place::Entry(Entry::Reaction(0))]);
    }

    #[test]
    fn points_choose_the_arc_they_point_at() {
        assert_eq!(toggle_at(4, 0.0, -0.9), Some(0));
        assert_eq!(toggle_at(4, 0.5, 0.1), Some(1));
        assert_eq!(toggle_at(4, -0.5, 0.1), Some(3));
        assert_eq!(toggle_at(4, 0.1, 0.1), None);
        assert_eq!(toggle_at(0, 0.9, 0.0), None);
    }

    #[test]
    fn an_arc_that_is_on_is_thicker() {
        let size = 200;
        let mut pixels = Vec::new();
        let mut ink = |on: u64| {
            draw(&mut pixels, size, 3, None, on);
            pixels.chunks(4).map(|pixel| pixel[3] as u32).sum::<u32>()
        };
        let [none, one, all] = [0, 0b001, 0b111].map(&mut ink);
        assert!(none < one && one < all);
        assert_eq!(ink(0), none, "nothing is left of the last picture");
    }
}
