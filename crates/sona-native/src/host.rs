//! Everything behind the C ABI: who is in the scene, what each of them wears, and who is told about it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::{CStr, CString};
use std::path::PathBuf;
use std::ptr::null;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{Mat4, Vec3};
use serde_json::{Value, json};
use sona::instance::{HEADS, Mood};
use sona::look::Change;
use sona::manifest::{Reaction, Tier};
use sona::pose::Pose;
use sona::protocol::Outfit;
use sona::strike::Strike;
use sona::{Avatar, HumanBone, Instance, Rig, Stance, Trigger};
use sona_net::{Client, Event, Status};

use crate::audio::Audio;
use crate::layout::Layout;
use crate::library::{Library, Loaded, Lookup, RESCAN, Stamp, stamp};
use crate::microphone::Microphone;
use crate::settings::{Height, Settings};
use crate::view::{Frame, Image, Model, ModelView};
use crate::wheel::{self, Entry, Now, Place, Wheel};

const SAMPLES: [(&str, &[u8]); 2] = [
    ("pip.sona", include_bytes!(concat!(env!("OUT_DIR"), "/pip.sona"))),
    ("rusk.sona", include_bytes!(concat!(env!("OUT_DIR"), "/rusk.sona"))),
];

/// The smallest and the largest avatar that the settings allow.
const SIZES: [f32; 2] = [0.5, 2.0];

/// A smaller share of the full health is no reason to cry out.
const SCRATCH: f32 = 0.02;

pub struct Host {
    home: PathBuf,
    game: String,
    settings: Settings,
    /// The state of the settings file when it was last read, and when that was.
    saved: Option<Stamp>,
    looked: Instant,
    library: Library,
    audio: Audio,
    /// Open while the player wants to be heard and wears an avatar.
    microphone: Option<Microphone>,
    is_deaf: bool,
    rigs: Vec<Arc<Rig>>,
    characters: HashMap<u32, Character>,
    last_character: u32,
    network: Network,
    /// Changes whenever [`Host::state`] would.
    revision: u32,
    state: CString,
    wheel: Option<Wheel>,
    wheel_view: CString,
    wheel_revision: u32,
    wheel_picture: (Vec<u8>, Image),
}

#[derive(Default)]
struct Network {
    client: Option<Client>,
    /// This player's id, already made anonymous.
    me: Option<String>,
    status: Option<Status>,
    others: HashMap<String, Outfit>,
    told: Option<Outfit>,
    watched: BTreeSet<String>,
}

#[derive(Clone, PartialEq)]
pub enum Wearer {
    /// The player on this computer, wearing the avatar from the settings.
    Me,
    /// Another player, by [`Host::pseudonym`].
    Player(String),
    /// Anything that wears one fixed avatar: previews, mobs, NPCs.
    Fixed(String),
}

struct Character {
    wearer: Wearer,
    rig: Arc<Rig>,
    root: Mat4,
    /// Bit sets of the active state [`Trigger`]s, as the game reports them and as the player plays them.
    states: u32,
    played: u32,
    stance: Stance,
    speech: f32,
    mood: Mood,
    /// See [`Instance::tail`].
    tail: Option<[Vec3; 2]>,
    strike: Option<Arc<Strike>>,
    /// When it last made a sound by itself.
    spoke: Option<Instant>,
    /// Boxed, because games keep the address of the frame in it.
    dressed: Option<Box<Dressed>>,
}

struct Dressed {
    key: String,
    instance: Instance,
    model: ModelView,
    frame: Frame,
}

// The pointers in `Frame` and `ModelView` lead into the instance next to them, which moves along.
unsafe impl Send for Host {}

impl Host {
    pub fn start(home: PathBuf, game: &str) -> std::io::Result<Self> {
        let avatars = home.join("avatars");
        if !avatars.exists() {
            std::fs::create_dir_all(&avatars)?;
            for (file, sample) in SAMPLES {
                std::fs::write(avatars.join(file), sample)?;
            }
        }
        let settings = Settings::load(&home.join("settings.json"));
        Ok(Self {
            library: Library::open(&home, game, settings.max_texture),
            game: game.to_owned(),
            home,
            settings,
            saved: None,
            looked: Instant::now(),
            audio: Audio::default(),
            microphone: None,
            is_deaf: false,
            rigs: Vec::new(),
            characters: HashMap::new(),
            last_character: 0,
            network: Network::default(),
            revision: 1,
            state: CString::default(),
            wheel: None,
            wheel_view: CString::default(),
            wheel_revision: 0,
            wheel_picture: (Vec::new(), Image { pixels: null(), width: 0, height: 0 }),
        })
    }

    /// Runs once per frame. Returns the revision of [`Host::state`].
    pub fn tick(&mut self) -> u32 {
        self.follow_file();
        if self.library.poll() {
            self.revision += 1;
        }
        while let Some(event) = self.network.client.as_ref().and_then(Client::poll) {
            self.receive(event);
        }
        self.follow_voice();
        self.tell_my_outfit();
        self.watch_players();
        self.revision
    }

    pub fn state(&mut self) -> &CStr {
        let played = self.me().map_or(0, |(_, me)| me.played);
        let Self { settings, library, network, .. } = self;
        let worn = Some(&settings.avatar).filter(|avatar| !avatar.is_empty()).map(|avatar| library.get(avatar));
        let wearing = match worn {
            None => Value::Null,
            Some(Lookup::Ready(loaded)) => {
                let manifest = &loaded.avatar.manifest;
                let on = my_toggles(settings, &loaded.avatar);
                let toggles: Vec<Value> =
                    manifest.toggles.keys().zip(on).map(|(name, on)| json!({ "name": name, "on": on })).collect();
                let now = Now { manifest, toggles: my_toggles(settings, &loaded.avatar), played };
                let wheel: Vec<Value> = wheel::entries(manifest).iter().map(|entry| now.describe(entry)).collect();
                json!({ "status": "ready", "name": manifest.name, "toggles": toggles, "wheel": wheel })
            }
            Some(Lookup::Loading) => json!({ "status": "loading" }),
            Some(Lookup::Failed(reason)) => json!({ "status": "failed", "reason": reason }),
            Some(Lookup::Missing) => json!({ "status": "failed", "reason": "This avatar is no longer in the avatars folder." }),
        };
        let network = match network.status {
            None | Some(Status::Offline) => "offline",
            Some(Status::Connecting) => "connecting",
            Some(Status::Online) => "online",
            Some(Status::Taken) => "taken",
        };
        let audience = match settings {
            _ if settings.is_private(&settings.avatar) => "private",
            _ if settings.relay().is_none() => "nobody",
            _ if settings.friends_only => "friends",
            _ => "everybody",
        };
        let mut state = json!({
            "folder": self.home.join("avatars"),
            "avatars": library.entries,
            "wearing": wearing,
            "body": settings.body(&settings.avatar),
            "settings": settings,
            "network": network,
            "audience": audience,
            "deaf": self.is_deaf,
        });
        // No game needs it, and other mods can read what menus know.
        state["settings"]["code"].take();
        self.state = CString::new(state.to_string()).unwrap_or_default();
        &self.state
    }

    /// Menus know one body, that of the worn avatar, and call it `body`.
    pub fn change_settings(&mut self, patch: &Value) -> Result<(), String> {
        let mut patch = patch.clone();
        if let Some(body) = patch.as_object_mut().and_then(|patch| patch.remove("body")) {
            patch["bodies"] = json!({ self.settings.avatar.as_str(): body });
        }
        let settings = self.settings.change(&self.home.join("settings.json"), &patch)?;
        self.adopt(settings);
        Ok(())
    }

    /// Takes over what another game or the app has saved.
    fn follow_file(&mut self) {
        if self.looked.elapsed() < RESCAN {
            return;
        }
        self.looked = Instant::now();
        let file = self.home.join("settings.json");
        let saved = stamp(&file);
        if saved != self.saved {
            self.saved = saved;
            Settings::read(&file).into_iter().for_each(|settings| self.adopt(settings));
        }
    }

    fn adopt(&mut self, settings: Settings) {
        if settings == self.settings {
            return;
        }
        if settings.avatar != self.settings.avatar {
            self.stop_playing();
        }
        let old = std::mem::replace(&mut self.settings, settings);
        if old.max_texture != self.settings.max_texture {
            self.library = Library::open(&self.home, &self.game, self.settings.max_texture);
        }
        if (old.relay(), old.circle()) != (self.settings.relay(), self.settings.circle()) {
            self.connect();
        }
        for character in self.characters.values_mut() {
            character.follow_settings(&self.settings);
        }
        self.revision += 1;
    }

    pub fn set_toggle(&mut self, name: &str, on: bool) {
        let mut switched = BTreeMap::from([(name.to_owned(), on)]);
        if let Lookup::Ready(loaded) = self.library.get(&self.settings.avatar) {
            switched.extend(loaded.avatar.manifest.switched(name, on).map(|(name, on)| (name.to_owned(), on)));
        }
        let patch = json!({ "toggles": { self.settings.avatar.as_str(): switched } });
        // Only a full or read-only disk can fail here, and the toggle is not worth a crash.
        let _ = self.change_settings(&patch);
    }

    /// The first character that was added for the player. It is their body, and others can be their arms.
    fn me(&self) -> Option<(u32, &Character)> {
        let mine = self.characters.iter().filter(|(_, character)| character.wearer == Wearer::Me);
        mine.min_by_key(|(id, _)| **id).map(|(id, me)| (*id, me))
    }

    fn worn(&mut self) -> Option<Arc<Avatar>> {
        match self.library.get(&self.settings.avatar) {
            Lookup::Ready(loaded) => Some(loaded.avatar.clone()),
            _ => None,
        }
    }

    pub fn open_wheel(&mut self) -> bool {
        self.wheel = self.worn().and_then(|avatar| Wheel::open(&avatar.manifest));
        self.look_at_wheel();
        self.wheel.is_some()
    }

    pub fn point_at_wheel(&mut self, x: f32, y: f32) -> u32 {
        if let Some(wheel) = &mut self.wheel {
            wheel.point(x, y);
        }
        self.look_at_wheel();
        self.wheel_revision
    }

    pub fn wheel_view(&self) -> &CStr {
        &self.wheel_view
    }

    /// Finds out whether the wheel looks different now. An avatar that disappears takes its wheel along.
    fn look_at_wheel(&mut self) {
        let view = self.with_wheel(|wheel, now| wheel.view(now)).unwrap_or_default();
        let view = CString::new(view.to_string()).unwrap_or_default();
        if view != self.wheel_view {
            self.wheel_view = view;
            self.wheel_revision += 1;
        }
    }

    fn with_wheel<T>(&mut self, show: impl FnOnce(&Wheel, &Now) -> T) -> Option<T> {
        let avatar = self.worn()?;
        let played = self.me().map_or(0, |(_, me)| me.played);
        let now = Now { manifest: &avatar.manifest, toggles: my_toggles(&self.settings, &avatar), played };
        Some(show(self.wheel.as_ref()?, &now))
    }

    pub fn draw_wheel(&mut self, size: u32) -> Option<&Image> {
        let mut pixels = std::mem::take(&mut self.wheel_picture.0);
        self.with_wheel(|wheel, now| wheel.draw(now, &mut pixels, size))?;
        let image = Image { pixels: pixels.as_ptr(), width: size, height: size };
        self.wheel_picture = (pixels, image);
        Some(&self.wheel_picture.1)
    }

    pub fn press_wheel(&mut self) {
        let entry = self.wheel.as_mut().and_then(Wheel::press);
        self.act(entry);
    }

    pub fn back_on_wheel(&mut self) -> bool {
        self.wheel.as_mut().is_some_and(Wheel::back)
    }

    pub fn turn_wheel(&mut self, pages: i32) {
        if let Some(wheel) = &mut self.wheel {
            wheel.turn(pages);
        }
    }

    pub fn release_wheel(&mut self) -> bool {
        let Some(wheel) = &mut self.wheel else { return false };
        let (stays, entry) = wheel.release();
        self.act(entry);
        if !stays {
            self.close_wheel();
        }
        stays
    }

    pub fn close_wheel(&mut self) {
        self.wheel = None;
    }

    fn act(&mut self, entry: Option<Entry>) {
        let Some(avatar) = self.worn() else { return };
        match entry {
            Some(Entry::Toggle(i)) => {
                let (name, _) = avatar.manifest.toggles.get_index(i).expect("the wheel knows the avatar");
                self.set_toggle(name, !my_toggles(&self.settings, &avatar)[i]);
            }
            Some(Entry::Reaction(i)) => self.play(&avatar.manifest.reactions[i]),
            _ => {}
        }
    }

    pub fn play_by_name(&mut self, name: &str) {
        let avatar = self.worn();
        if let Some(reaction) = avatar.as_ref().and_then(|avatar| avatar.manifest.reactions.get(name)) {
            self.play(reaction);
        }
    }

    /// Lets the player's avatar react as if something had happened. States last until they are played again.
    fn play(&mut self, reaction: &Reaction) {
        let Some((id, me)) = self.me() else { return };
        let value = match reaction.on {
            state if state.is_state() => f32::from(me.played >> state as u32 & 1 == 0),
            _ if reaction.tier == Some(Tier::Small) => 0.1,
            _ => 1.0,
        };
        self.happen(id, reaction.on, value, true);
        self.revision += 1;
    }

    /// The next avatar does not take over what the player played with this one.
    fn stop_playing(&mut self) {
        let Some((id, me)) = self.me() else { return };
        let played = me.played;
        for state in states_in(played) {
            self.happen(id, state, 0.0, true);
        }
    }

    /// Dresses a character as the player would look after a click on the wheel, or looks after they clicked.
    pub fn try_on(&mut self, id: u32) {
        let Some(avatar) = self.worn() else { return };
        let (chosen, done) = self.wheel.as_ref().map_or((None, false), |wheel| (wheel.chosen(), wheel.done));
        let played = self.me().map_or(0, |(_, me)| me.played);
        let mut toggles = my_toggles(&self.settings, &avatar);
        let mut look = Change::default();
        match chosen {
            Some(Place::Entry(Entry::Toggle(i))) if !done => {
                let (name, _) = avatar.manifest.toggles.get_index(i).expect("the wheel knows the avatar");
                for (name, on) in avatar.manifest.switched(name, !toggles[i]) {
                    avatar.manifest.toggles.get_index_of(name).into_iter().for_each(|i| toggles[i] = on);
                }
            }
            Some(Place::Entry(Entry::Reaction(i))) => {
                let reaction = &avatar.manifest.reactions[i];
                let is_on = played >> reaction.on as u32 & 1 != 0;
                if !reaction.on.is_state() || is_on == done {
                    look = Change::resolve(&reaction.look, &avatar.model, |_, _, _| {});
                }
            }
            _ => {}
        }
        let Some(dressed) = self.characters.get_mut(&id).and_then(|character| character.dressed.as_mut()) else { return };
        if Arc::ptr_eq(dressed.instance.avatar(), &avatar) {
            toggles.into_iter().enumerate().for_each(|(i, on)| dressed.instance.set_toggle(i, on));
            dressed.instance.hold(look);
        }
    }

    pub fn add_rig(&mut self, rig: Rig) -> u32 {
        self.rigs.push(Arc::new(rig));
        self.rigs.len() as u32 - 1
    }

    pub fn add_character(&mut self, rig: u32, wearer: Wearer) -> Option<u32> {
        let rig = self.rigs.get(rig as usize)?.clone();
        let outfit = if let Wearer::Player(name) = &wearer { self.network.others.get(name) } else { None };
        let states = outfit.map_or(0, |outfit| outfit.states.iter().fold(0, |set, state| set | 1 << *state as u32));
        let character = Character {
            wearer,
            rig,
            root: Mat4::IDENTITY,
            states,
            played: 0,
            stance: Stance::default(),
            mood: Mood::Calm,
            tail: None,
            strike: None,
            speech: 0.0,
            spoke: None,
            dressed: None,
        };
        self.last_character += 1;
        self.characters.insert(self.last_character, character);
        Some(self.last_character)
    }

    pub fn set_stance(&mut self, id: u32, stance: Stance) {
        if let Some(character) = self.characters.get_mut(&id) {
            character.stance = stance;
        }
    }

    pub fn set_mood(&mut self, id: u32, mood: Mood) {
        if let Some(character) = self.characters.get_mut(&id) {
            character.mood = mood;
        }
    }

    pub fn set_tail(&mut self, id: u32, ways: Option<[Vec3; 2]>) {
        if let Some(character) = self.characters.get_mut(&id) {
            character.tail = ways;
        }
    }

    pub fn set_strike(&mut self, id: u32, strike: Option<Strike>) {
        if let Some(character) = self.characters.get_mut(&id) {
            character.strike = strike.map(Arc::new);
        }
    }

    pub fn set_speech(&mut self, id: u32, loudness: f32) {
        if let Some(character) = self.characters.get_mut(&id) {
            character.speech = loudness;
        }
    }

    pub fn remove_character(&mut self, id: u32) {
        self.characters.remove(&id);
    }

    /// Poses a character. None means it wears no avatar, or none that is ready, and the game draws its own.
    pub fn pose(&mut self, id: u32, pose: Option<&Pose>, root: Mat4, dt: f32) -> Option<&Frame> {
        let character = self.characters.get_mut(&id)?;
        let (key, outfit) = match &character.wearer {
            Wearer::Me => (self.settings.avatar.clone(), None),
            Wearer::Fixed(avatar) => (avatar.clone(), None),
            Wearer::Player(name) => {
                let outfit = self.network.others.get(name).filter(|_| self.settings.show_others);
                let package = outfit.and_then(|outfit| outfit.package.clone());
                (package.filter(|package| !self.settings.is_hidden(package)).unwrap_or_default(), outfit)
            }
        };
        if key.is_empty() {
            character.dressed = None;
            return None;
        }
        match self.library.get(&key) {
            Lookup::Ready(loaded) => {
                let worn = character.dressed.as_ref().map(|dressed| dressed.instance.avatar());
                if !worn.is_some_and(|worn| Arc::ptr_eq(worn, &loaded.avatar)) {
                    character.dress(&key, loaded);
                    character.follow_settings(&self.settings);
                }
            }
            Lookup::Loading => {}
            Lookup::Failed(_) => character.dressed = None,
            Lookup::Missing => {
                if let (Some(client), Some(_)) = (&self.network.client, outfit) {
                    client.fetch(&key);
                    self.library.expect_download(key.clone());
                }
            }
        }

        let dressed = character.dressed.as_mut().filter(|dressed| dressed.key == key)?;
        if let Some(outfit) = outfit {
            outfit.toggles.iter().enumerate().for_each(|(i, on)| dressed.instance.set_toggle(i, *on));
            dressed.instance.scale = outfit.scale.clamp(0.1, 10.0);
        }
        character.root = root;
        dressed.instance.stance = character.stance;
        dressed.instance.mood = character.mood;
        dressed.instance.tail = character.tail;
        dressed.instance.strike(character.strike.clone());
        let voice = self.microphone.as_ref().filter(|_| character.wearer == Wearer::Me).and_then(Microphone::loudness);
        dressed.instance.speech = character.speech.max(voice.unwrap_or(0.0));
        // Menus show avatars in no place at all, and somebody stands in front of them.
        dressed.instance.camera = (root != Mat4::IDENTITY).then_some(self.audio.listener);
        dressed.instance.update(pose, root, dt);
        dressed.frame.refresh(&dressed.instance);
        Some(&dressed.frame)
    }

    pub fn model(&self, id: u32) -> Option<&Model> {
        Some(&self.characters.get(&id)?.dressed.as_ref()?.model.model)
    }

    pub fn bone(&self, id: u32, bone: HumanBone) -> Option<Mat4> {
        self.characters.get(&id)?.dressed.as_ref()?.instance.bone(bone)
    }

    /// See [`sona::model::Model::shares`]. Returns false without an avatar, or when `out` has another length than its vertices.
    pub fn shares(&self, id: u32, bones: u64, out: &mut [u8]) -> bool {
        let Some(dressed) = self.characters.get(&id).and_then(|character| character.dressed.as_ref()) else { return false };
        let model = &dressed.instance.avatar().model;
        if model.vertices.len() != out.len() {
            return false;
        }
        out.iter_mut().zip(model.shares(bones)).for_each(|(out, share)| *out = share);
        true
    }

    pub fn eyes(&self, id: u32) -> Option<Vec3> {
        self.characters.get(&id)?.dressed.as_ref()?.instance.eyes()
    }

    pub fn muzzle(&self, id: u32) -> Option<(Vec3, f32)> {
        self.characters.get(&id)?.dressed.as_ref()?.instance.muzzle()
    }

    /// Writes a posed character's vertices into the game's own memory.
    ///
    /// # Safety
    /// See [`Layout::write`].
    pub unsafe fn write(&self, id: u32, layout: &Layout, transform: Mat4, out: *mut u8, capacity: usize) -> bool {
        let dressed = self.characters.get(&id).and_then(|character| character.dressed.as_ref());
        dressed.is_some_and(|dressed| unsafe { layout.write(dressed.instance.vertices(), transform, out, capacity) })
    }

    /// Games may report a state every frame; only its start and end count. A person drawn as several characters, such as
    /// a body and first-person arms, reacts as one.
    pub fn trigger(&mut self, id: u32, trigger: Trigger, value: f32) {
        self.happen(id, trigger, value, false);
    }

    fn happen(&mut self, id: u32, trigger: Trigger, value: f32, is_played: bool) {
        let Some(character) = self.characters.get_mut(&id) else { return };
        if !character.notices(trigger, value, is_played) {
            return;
        }
        let wearer = character.wearer.clone();
        let position = character.rig.basis.import(character.root).w_axis.truncate();
        let sounds = character.react(trigger, value);
        if !sounds.is_empty() && (is_played || character.speaks(trigger, value)) {
            for sound in sounds {
                self.audio.play(&sound, position, self.settings.volume);
            }
        }
        // States go with the outfit, so that those who come later see them too.
        if let (Wearer::Me, Some(client), false) = (&wearer, &self.network.client, trigger.is_state()) {
            client.react(trigger, value);
        }
        if !matches!(wearer, Wearer::Fixed(_)) {
            let twins = self.characters.iter_mut().filter(|(other, twin)| **other != id && twin.wearer == wearer);
            for (_, twin) in twins {
                if twin.notices(trigger, value, is_played) {
                    twin.react(trigger, value);
                }
            }
        }
    }

    /// `camera` is a matrix in the space of the first rig.
    pub fn listen(&mut self, camera: Mat4) {
        if let Some(rig) = self.rigs.first() {
            self.audio.listener = rig.basis.import(camera);
        }
    }

    /// Goes online as `player`, so that others who use Sona see this player's avatar.
    pub fn join(&mut self, player: &str) {
        self.network.me = Some(self.pseudonym(player));
        self.connect();
    }

    pub fn leave(&mut self) {
        self.network = Network::default();
        self.revision += 1;
    }

    fn connect(&mut self) {
        let me = self.network.me.take();
        self.leave();
        self.network.client = self
            .settings
            .relay()
            .zip(me.as_ref())
            .map(|(relay, me)| Client::join(relay, me, sona_net::secret(&self.home), &self.settings.circle()));
        self.network.me = me;
    }

    fn receive(&mut self, event: Event) {
        match event {
            Event::Status(status) => {
                self.network.status = Some(status);
                self.revision += 1;
            }
            Event::Wears { player, outfit } => {
                let wearer = Wearer::Player(player.clone());
                if let Some(id) = self.characters.iter().find(|(_, other)| other.wearer == wearer).map(|(id, _)| *id) {
                    for state in Trigger::ALL.into_iter().filter(|trigger| trigger.is_state()) {
                        self.trigger(id, state, outfit.states.contains(&state).into());
                    }
                }
                self.network.others.insert(player, outfit);
            }
            Event::Left { player } => {
                self.network.others.remove(&player);
            }
            Event::Reacts { player, trigger, value } => {
                let player = Wearer::Player(player);
                if let Some(id) = self.characters.iter().find(|(_, other)| other.wearer == player).map(|(id, _)| *id) {
                    self.trigger(id, trigger, value);
                }
            }
            Event::Package { hash, bytes } => self.library.receive(hash, bytes),
            Event::Failed { hash, reason } => self.library.fail(hash, reason),
        }
    }

    /// The microphone is open only while it moves a mouth.
    fn follow_voice(&mut self) {
        let wanted = self.settings.microphone && self.me().is_some_and(|(_, me)| me.dressed.is_some());
        if wanted != self.microphone.is_some() {
            self.microphone = wanted.then(Microphone::open);
        }
        let is_deaf = self.microphone.as_ref().is_some_and(|microphone| microphone.loudness().is_none());
        if is_deaf != self.is_deaf {
            self.is_deaf = is_deaf;
            self.revision += 1;
        }
    }

    fn tell_my_outfit(&mut self) {
        let Some(client) = &self.network.client else { return };
        let (outfit, package) = match self.library.get(&self.settings.avatar) {
            _ if self.settings.is_private(&self.settings.avatar) => (Outfit::default(), None),
            Lookup::Loading => return,
            Lookup::Ready(loaded) if !self.settings.avatar.is_empty() => {
                let me = self.characters.iter().filter(|(_, other)| other.wearer == Wearer::Me).min_by_key(|(id, _)| **id);
                let scale = me.and_then(|(_, me)| Some(me.dressed.as_ref()?.instance.scale)).unwrap_or(1.0);
                let states = me.map_or(0, |(_, me)| me.states | me.played);
                let toggles = my_toggles(&self.settings, &loaded.avatar);
                let outfit = Outfit { package: Some(loaded.hash.clone()), toggles, scale, states: states_in(states).collect() };
                (outfit, Some(loaded.package.clone()))
            }
            _ => (Outfit::default(), None),
        };
        if self.network.told.as_ref() != Some(&outfit) {
            client.wear(outfit.clone(), package);
            self.network.told = Some(outfit);
        }
    }

    fn watch_players(&mut self) {
        let Some(client) = &self.network.client else { return };
        let players: BTreeSet<String> = self
            .characters
            .values()
            .filter_map(|character| if let Wearer::Player(name) = &character.wearer { Some(name.clone()) } else { None })
            .collect();
        if self.network.watched != players {
            self.network.others.retain(|name, _| players.contains(name));
            client.watch(players.iter().cloned().collect());
            self.network.watched = players;
        }
    }

    /// Turns the id a game knows a player by into the one the relay knows.
    pub fn pseudonym(&self, player: &str) -> String {
        sona_net::pseudonym(&self.game, player)
    }
}

impl Character {
    /// Remembers a state. Returns whether the trigger is news.
    fn notices(&mut self, trigger: Trigger, value: f32, is_played: bool) -> bool {
        let before = self.states | self.played;
        if trigger.is_state() {
            let states = if is_played { &mut self.played } else { &mut self.states };
            let bit = 1 << trigger as u32;
            *states = if value > 0.0 { *states | bit } else { *states & !bit };
        }
        !trigger.is_state() || self.states | self.played != before
    }

    /// Whether it makes a sound now. If so, it is silent for a while.
    fn speaks(&mut self, trigger: Trigger, value: f32) -> bool {
        let speaks = silence(trigger, value).is_some_and(|silence| self.spoke.is_none_or(|spoke| spoke.elapsed() >= silence));
        if speaks {
            self.spoke = Some(Instant::now());
        }
        speaks
    }

    /// Changes the look and returns the sounds that go with it.
    fn react(&mut self, trigger: Trigger, value: f32) -> Vec<Arc<[u8]>> {
        let Some(dressed) = &mut self.dressed else { return Vec::new() };
        let sounds = dressed.instance.trigger(trigger, value);
        sounds.iter().map(|sound| dressed.instance.avatar().sounds[sound].clone()).collect()
    }

    fn dress(&mut self, key: &str, loaded: &Loaded) {
        let mut instance = Instance::new(loaded.avatar.clone(), self.rig.clone());
        let states = self.states | self.played;
        for state in states_in(states) {
            instance.trigger(state, 1.0);
        }
        self.dressed = Some(Box::new(Dressed {
            key: key.to_owned(),
            model: ModelView::new(&loaded.avatar.model),
            frame: Frame::new(loaded.number),
            instance,
        }));
    }

    fn follow_settings(&mut self, settings: &Settings) {
        let Some(dressed) = &mut self.dressed else { return };
        let instance = &mut dressed.instance;
        if dressed.key == settings.avatar {
            let toggles = my_toggles(settings, instance.avatar());
            toggles.into_iter().enumerate().for_each(|(i, on)| instance.set_toggle(i, on));
        }
        if !matches!(self.wearer, Wearer::Player(_)) {
            // Joints that follow the game already have its size.
            let fit = settings.height == Height::Game && !self.rig.follow_joints;
            let body = settings.body(&dressed.key);
            let size = if self.rig.follow_joints { 1.0 } else { body.size.clamp(SIZES[0], SIZES[1]) };
            instance.scale = size * if fit { instance.game_scale() } else { 1.0 };
            instance.head = body.head.clamp(HEADS[0], HEADS[1]);
            instance.swing = body.swing.clamp(0.0, 1.0);
        }
    }
}

/// How long somebody must have been silent to make a sound of this. Games report every shot, every kill and every moment in a fire,
/// and nobody has a voice for all of them. None for a scratch, which nobody comments on.
fn silence(trigger: Trigger, value: f32) -> Option<Duration> {
    let seconds = match trigger {
        Trigger::Dying | Trigger::Dead => 0.0,
        Trigger::Damaged if value < SCRATCH => return None,
        Trigger::Damaged if Tier::of(value) == Tier::Big => 0.5,
        Trigger::Attacking | Trigger::Killing => 12.0,
        _ => 2.0,
    };
    Some(Duration::from_secs_f32(seconds))
}

/// The triggers in a bit set of them.
fn states_in(set: u32) -> impl Iterator<Item = Trigger> {
    Trigger::ALL.into_iter().filter(move |trigger| set & 1 << *trigger as u32 != 0)
}

fn my_toggles(settings: &Settings, avatar: &Avatar) -> Vec<bool> {
    let saved = settings.toggles.get(&avatar.manifest.id);
    avatar
        .manifest
        .toggles
        .iter()
        .map(|(name, toggle)| saved.and_then(|saved| saved.get(name)).copied().unwrap_or(toggle.on))
        .collect()
}

/// `SONA_HOME`, or the `Sona` folder in the user's application data. Proton gives every game a Windows of its own, so games there use
/// the folder of the Linux around them, as all others do.
pub fn default_home() -> Option<PathBuf> {
    let around_wine = || std::env::var("WINEHOMEDIR").ok().map(|home| linux_data(&home)).filter(|data| data.is_dir());
    let data = || Some(around_wine().or_else(dirs::data_dir)?.join("Sona"));
    std::env::var_os("SONA_HOME").map(PathBuf::from).or_else(data)
}

/// The usual folder for application data below a home that Wine names, such as `\??\Z:\home\robin` or `\??\unix\home\robin`.
fn linux_data(home: &str) -> PathBuf {
    let home = home.trim_start_matches(['\\', '?']);
    let home = home.strip_prefix("unix").map_or(home.to_owned(), |home| format!("Z:{home}"));
    PathBuf::from(home + r"\.local\share")
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use sona::{Basis, HUMAN_BONES};

    use super::*;
    use crate::settings::RELAY;

    #[test]
    fn finds_the_linux_around_wine() {
        for home in [r"\??\Z:\home\robin", r"\\?\Z:\home\robin", r"\??\unix\home\robin", r"\\?\unix\home\robin"] {
            assert_eq!(linux_data(home).to_str(), Some(r"Z:\home\robin\.local\share"));
        }
    }

    /// Ticks until `ready` returns something, as a game would every frame.
    fn wait<T>(host: &mut Host, mut ready: impl FnMut(&mut Host) -> Option<T>) -> T {
        let start = Instant::now();
        loop {
            host.tick();
            if let Some(value) = ready(host) {
                return value;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn state(host: &mut Host) -> Value {
        serde_json::from_str(host.state().to_str().unwrap()).unwrap()
    }

    #[test]
    fn first_start_has_the_samples_and_remembers_choices() {
        let home = tempfile::tempdir().unwrap();
        let mut host = Host::start(home.path().to_owned(), "minecraft").unwrap();
        let rest = std::array::from_fn(|i| (i == 0).then(|| Mat4::from_translation(Vec3::Y)));
        let rig = host.add_rig(Rig::new(Basis::ENGINE, &rest));
        let me = host.add_character(rig, Wearer::Me).unwrap();
        assert!(host.pose(me, None, Mat4::IDENTITY, 0.016).is_none(), "nobody chose an avatar yet");

        let avatars =
            wait(&mut host, |host| Some(state(host)["avatars"].clone()).filter(|all| all.as_array().unwrap().len() == 2));
        assert_eq!([&avatars[0]["id"], &avatars[1]["id"]], ["dev.sona.pip", "dev.sona.rusk"]);
        host.change_settings(&json!({ "avatar": "dev.sona.rusk" })).unwrap();
        let pose = [Mat4::from_translation(Vec3::Y); HUMAN_BONES];
        let vertices = wait(&mut host, |host| Some(host.pose(me, Some(&pose), Mat4::IDENTITY, 0.016)?.vertex_count));
        assert!(vertices > 1000);

        let toggle = state(&mut host)["wearing"]["toggles"][0].clone();
        host.set_toggle(toggle["name"].as_str().unwrap(), !toggle["on"].as_bool().unwrap());
        drop(host);
        let mut host = Host::start(home.path().to_owned(), "minecraft").unwrap();
        let again = wait(&mut host, |host| state(host)["wearing"]["toggles"].get(0).cloned());
        assert_ne!(again["on"], toggle["on"]);
    }

    #[test]
    fn the_player_is_as_large_as_they_like() {
        let home = tempfile::tempdir().unwrap();
        let mut host = Host::start(home.path().to_owned(), "minecraft").unwrap();
        let rest = std::array::from_fn(|i| (i == 0).then(|| Mat4::from_translation(Vec3::Y)));
        let rig = host.add_rig(Rig::new(Basis::ENGINE, &rest));
        let me = host.add_character(rig, Wearer::Me).unwrap();
        host.change_settings(&json!({ "avatar": "dev.sona.rusk" })).unwrap();
        let mut hips = |size: f32| {
            host.change_settings(&json!({ "body": { "size": size } })).unwrap();
            wait(&mut host, |host| host.pose(me, None, Mat4::IDENTITY, 0.0).map(|_| ()));
            host.bone(me, HumanBone::Hips).unwrap().w_axis.y
        };
        let own = hips(1.0);
        assert!((hips(1.5) - own * 1.5).abs() < 1e-3);
        assert!((hips(100.0) - own * SIZES[1]).abs() < 1e-3);
        assert_eq!(state(&mut host)["body"]["size"], 100.0);
        host.change_settings(&json!({ "avatar": "dev.sona.pip" })).unwrap();
        assert_eq!(state(&mut host)["body"]["size"], 1.0, "every avatar has its own body");
    }

    #[test]
    fn the_wheel_switches_toggles_and_plays_reactions() {
        let home = tempfile::tempdir().unwrap();
        let mut host = Host::start(home.path().to_owned(), "minecraft").unwrap();
        let rest = std::array::from_fn(|i| (i == 0).then(|| Mat4::from_translation(Vec3::Y)));
        let rig = host.add_rig(Rig::new(Basis::ENGINE, &rest));
        let me = host.add_character(rig, Wearer::Me).unwrap();
        let mirror = host.add_character(rig, Wearer::Fixed("dev.sona.pip".into())).unwrap();
        assert!(!host.open_wheel(), "nobody chose an avatar yet");
        host.change_settings(&json!({ "avatar": "dev.sona.pip" })).unwrap();
        for id in [me, mirror] {
            wait(&mut host, |host| host.pose(id, None, Mat4::IDENTITY, 0.0).map(|_| ()));
        }
        assert!(host.open_wheel());
        let view = |host: &mut Host| -> Value { serde_json::from_str(host.wheel_view().to_str().unwrap()).unwrap() };
        let look = |host: &Host, id: u32| host.characters[&id].dressed.as_ref().unwrap().instance.look();

        // The first place is at the top.
        let before = (host.point_at_wheel(0.0, 0.0), look(&host, me), look(&host, mirror));
        assert_eq!((view(&mut host)["chosen"].clone(), view(&mut host)["effect"].clone()), (json!(-1), json!("none")));
        assert_ne!(host.point_at_wheel(0.0, -0.8), before.0);
        assert_eq!(
            (view(&mut host)["places"][0]["name"].clone(), view(&mut host)["effect"].clone()),
            (json!("Jacket"), json!("off"))
        );
        host.try_on(mirror);
        assert_eq!((look(&host, me), look(&host, mirror) != before.2), (before.1, true), "only the mirror tries it on");
        let tried = look(&host, mirror);
        host.press_wheel();
        host.point_at_wheel(0.0, -0.9);
        host.try_on(mirror);
        assert_eq!(look(&host, mirror), tried, "after a click the avatar shows what came of it");
        host.point_at_wheel(0.0, 0.0);
        host.point_at_wheel(0.0, -0.8);
        host.try_on(mirror);
        assert_ne!(look(&host, mirror), tried, "whoever points at it again sees what the next click does");
        assert_eq!(state(&mut host)["wearing"]["toggles"][0], json!({ "name": "Jacket", "on": false }));
        assert_eq!(state(&mut host)["wearing"]["wheel"][0], json!({ "kind": "toggle", "name": "Jacket", "on": false }));

        // Every place of the ring once, until one leads to the reactions.
        let enter = |host: &mut Host, wanted: &dyn Fn(&Value) -> bool| {
            host.point_at_wheel(0.0, 0.0);
            let places = view(host)["places"].as_array().unwrap().clone();
            let turn = places.iter().position(wanted).unwrap() as f32 / places.len() as f32 * std::f32::consts::TAU;
            host.point_at_wheel(turn.sin() * 0.8, -turn.cos() * 0.8);
            host.press_wheel();
            host.point_at_wheel(0.0, 0.0);
        };
        enter(&mut host, &|place| place["kind"] == "reactions");
        assert_eq!(
            (view(&mut host)["title"].clone(), view(&mut host)["places"][0].clone()),
            (json!({ "kind": "reactions" }), json!({ "kind": "back" }))
        );
        enter(&mut host, &|place| place["name"] == "Dead");
        let dead = look(&host, me);
        assert_ne!(dead, before.1);
        host.trigger(me, Trigger::Dead, 0.0);
        assert_eq!(look(&host, me), dead, "the game says that nobody died, but the player wants to look like it");
        enter(&mut host, &|place| place["name"] == "Dead" && place["on"] == true);
        assert_ne!(look(&host, me), dead);
        assert!(!host.release_wheel(), "after clicks, letting go only closes");
        host.play_by_name("Dead");
        host.change_settings(&json!({ "avatar": "dev.sona.rusk" })).unwrap();
        assert_eq!(host.characters[&me].played, 0, "Rusk is not dead");
        assert!(host.draw_wheel(64).is_none());
    }

    #[test]
    fn nobody_cries_out_all_the_time() {
        let mut host = Host::start(tempfile::tempdir().unwrap().path().to_owned(), "minecraft").unwrap();
        let rig = host.add_rig(Rig::new(Basis::ENGINE, &std::array::from_fn(|_| None)));
        let me = host.add_character(rig, Wearer::Me).unwrap();
        let mut speaks = |ago: f32, trigger, value| {
            let character = host.characters.get_mut(&me).unwrap();
            character.spoke = Instant::now().checked_sub(Duration::from_secs_f32(ago));
            character.speaks(trigger, value)
        };
        assert!(!speaks(100.0, Trigger::Damaged, 0.01), "a scratch");
        assert!(speaks(3.0, Trigger::Damaged, 0.1));
        assert!(!speaks(1.0, Trigger::Damaged, 0.1));
        assert!(speaks(1.0, Trigger::Damaged, 0.3), "a hard hit hurts more");
        assert!(!speaks(5.0, Trigger::Attacking, 1.0) && !speaks(5.0, Trigger::Killing, 1.0));
        assert!(speaks(0.0, Trigger::Dying, 1.0), "nothing holds back the last sound");

        host.characters.get_mut(&me).unwrap().spoke = None;
        let shots = (0..100).filter(|_| host.characters.get_mut(&me).unwrap().speaks(Trigger::Attacking, 1.0)).count();
        assert_eq!(shots, 1);
    }

    #[test]
    fn games_and_the_app_change_the_same_settings() {
        let home = tempfile::tempdir().unwrap();
        let start = |game| Host::start(home.path().to_owned(), game).unwrap();
        let (mut one, mut other) = (start("minecraft"), start("bonelab"));
        one.change_settings(&json!({ "avatar": "dev.sona.pip" })).unwrap();
        // The other game has not looked at the file yet.
        other.change_settings(&json!({ "volume": 0.5 })).unwrap();
        assert_eq!(state(&mut other)["settings"]["avatar"], "dev.sona.pip");
        wait(&mut one, |host| (state(host)["settings"]["volume"] == 0.5).then_some(()));
    }

    #[test]
    fn no_version_loses_what_another_has_saved() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("settings.json");
        std::fs::write(&file, r#"{ "volume": 0.1, "private": { "wren": true }, "later": { "wanted": [1] } }"#).unwrap();
        let mut host = Host::start(home.path().to_owned(), "minecraft").unwrap();
        host.change_settings(&json!({ "volume": 0.5 })).unwrap();
        let saved: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!([&saved["volume"], &saved["later"]["wanted"]], [&json!(0.5), &json!([1])]);
        assert!(Settings::load(&file).is_private("wren"));

        std::fs::write(&file, "{").unwrap();
        assert_eq!(Settings::load(&file).relay(), None, "nobody knows what the player wanted");
        assert_eq!(Settings::load(&home.path().join("nothing")).relay(), Some(RELAY));
    }

    #[test]
    fn the_usual_relay_needs_no_address() {
        let home = tempfile::tempdir().unwrap();
        // Written before there was a usual relay.
        std::fs::write(home.path().join("settings.json"), r#"{ "relay": "" }"#).unwrap();
        let mut host = Host::start(home.path().to_owned(), "minecraft").unwrap();
        assert_eq!(host.settings.relay(), Some(RELAY));
        host.change_settings(&json!({ "relay": "http://10.0.0.2:7660" })).unwrap();
        assert_eq!(host.settings.relay(), Some("http://10.0.0.2:7660"));
        host.change_settings(&json!({ "friendsOnly": true, "code": "k7qm" })).unwrap();
        assert_eq!(host.settings.relay(), None, "anybody could guess this code");
        host.change_settings(&json!({ "code": "k7qm-2xvd 9tra" })).unwrap();
        assert_eq!((host.settings.relay(), host.settings.circle().as_str()), (Some("http://10.0.0.2:7660"), "K7QM2XVD9TRA"));
        assert_eq!(state(&mut host)["settings"]["code"], Value::Null);
        host.change_settings(&json!({ "online": false })).unwrap();
        assert_eq!(host.settings.relay(), None);
        host.join("somebody");
        assert!(host.network.client.is_none(), "nothing leaves the computer");
    }

    #[test]
    fn rejects_settings_it_does_not_understand() {
        let home = tempfile::tempdir().unwrap();
        let mut host = Host::start(home.path().to_owned(), "minecraft").unwrap();
        assert!(host.change_settings(&json!({ "volume": "loud" })).is_err());
        assert_eq!(state(&mut host)["settings"]["volume"], json!(0.8f32));
    }
}
