//! Everything behind the C ABI: who is in the scene, what each of them wears, and who is told about it.

use std::collections::{BTreeSet, HashMap};
use std::ffi::{CStr, CString};
use std::path::PathBuf;
use std::ptr::null;
use std::sync::Arc;
use std::time::Instant;

use glam::Mat4;
use serde_json::{Value, json};
use sona::pose::Pose;
use sona::protocol::Outfit;
use sona::{Avatar, HumanBone, Instance, Rig, Stance, Trigger};
use sona_net::{Client, Event, Status};

use crate::audio::Audio;
use crate::layout::Layout;
use crate::library::{Library, Loaded, Lookup, RESCAN, Stamp, stamp};
use crate::settings::{Height, Settings};
use crate::view::{Frame, Image, Model, ModelView};
use crate::wheel;

const SAMPLES: [(&str, &[u8]); 2] = [
    ("pip.sona", include_bytes!(concat!(env!("OUT_DIR"), "/pip.sona"))),
    ("rusk.sona", include_bytes!(concat!(env!("OUT_DIR"), "/rusk.sona"))),
];

pub struct Host {
    home: PathBuf,
    game: String,
    settings: Settings,
    /// The state of the settings file when it was last read, and when that was.
    saved: Option<Stamp>,
    looked: Instant,
    library: Library,
    audio: Audio,
    rigs: Vec<Arc<Rig>>,
    characters: HashMap<u32, Character>,
    last_character: u32,
    network: Network,
    /// Changes whenever [`Host::state`] would.
    revision: u32,
    state: CString,
    wheel: (Vec<u8>, Image),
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
    /// Bit set of the active state [`Trigger`]s.
    states: u32,
    stance: Stance,
    speech: f32,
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
            rigs: Vec::new(),
            characters: HashMap::new(),
            last_character: 0,
            network: Network::default(),
            revision: 1,
            state: CString::default(),
            wheel: (Vec::new(), Image { pixels: null(), width: 0, height: 0 }),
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
        self.tell_my_outfit();
        self.watch_players();
        self.revision
    }

    pub fn state(&mut self) -> &CStr {
        let Self { settings, library, network, .. } = self;
        let worn = Some(&settings.avatar).filter(|avatar| !avatar.is_empty()).map(|avatar| library.get(avatar));
        let wearing = match worn {
            None => Value::Null,
            Some(Lookup::Ready(loaded)) => {
                let manifest = &loaded.avatar.manifest;
                let on = my_toggles(settings, &loaded.avatar);
                let toggles: Vec<Value> =
                    manifest.toggles.keys().zip(on).map(|(name, on)| json!({ "name": name, "on": on })).collect();
                json!({ "status": "ready", "name": manifest.name, "toggles": toggles })
            }
            Some(Lookup::Loading) => json!({ "status": "loading" }),
            Some(Lookup::Failed(reason)) => json!({ "status": "failed", "reason": reason }),
            Some(Lookup::Missing) => json!({ "status": "failed", "reason": "This avatar is no longer in the avatars folder." }),
        };
        let network = match network.status {
            None | Some(Status::Offline) => "offline",
            Some(Status::Connecting) => "connecting",
            Some(Status::Online) => "online",
        };
        let state = json!({
            "folder": self.home.join("avatars"),
            "avatars": library.entries,
            "wearing": wearing,
            "settings": settings,
            "network": network,
        });
        self.state = CString::new(state.to_string()).unwrap_or_default();
        &self.state
    }

    pub fn change_settings(&mut self, patch: &Value) -> Result<(), String> {
        let settings = self.settings.change(&self.home.join("settings.json"), patch)?;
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
        let old = std::mem::replace(&mut self.settings, settings);
        if old.max_texture != self.settings.max_texture {
            self.library = Library::open(&self.home, &self.game, self.settings.max_texture);
        }
        if old.relay != self.settings.relay {
            self.connect();
        }
        for character in self.characters.values_mut() {
            character.follow_settings(&self.settings);
        }
        self.revision += 1;
    }

    pub fn set_toggle(&mut self, name: &str, on: bool) {
        let patch = json!({ "toggles": { self.settings.avatar.as_str(): { name: on } } });
        // Only a full or read-only disk can fail here, and the toggle is not worth a crash.
        let _ = self.change_settings(&patch);
    }

    pub fn try_on(&mut self, id: u32, on: u64) {
        let Some(dressed) = self.characters.get_mut(&id).and_then(|character| character.dressed.as_mut()) else { return };
        for toggle in 0..dressed.instance.toggles().len() {
            dressed.instance.set_toggle(toggle, on.checked_shr(toggle as u32).is_some_and(|bits| bits & 1 != 0));
        }
    }

    pub fn add_rig(&mut self, rig: Rig) -> u32 {
        self.rigs.push(Arc::new(rig));
        self.rigs.len() as u32 - 1
    }

    pub fn add_character(&mut self, rig: u32, wearer: Wearer) -> Option<u32> {
        let rig = self.rigs.get(rig as usize)?.clone();
        let character =
            Character { wearer, rig, root: Mat4::IDENTITY, states: 0, stance: Stance::default(), speech: 0.0, dressed: None };
        self.last_character += 1;
        self.characters.insert(self.last_character, character);
        Some(self.last_character)
    }

    pub fn set_stance(&mut self, id: u32, stance: Stance) {
        if let Some(character) = self.characters.get_mut(&id) {
            character.stance = stance;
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
                let outfit = self.network.others.get(name).filter(|_| self.settings.show_others)?;
                (outfit.package.clone()?, Some(outfit))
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
        dressed.instance.speech = character.speech;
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
        let Some(character) = self.characters.get_mut(&id) else { return };
        if !character.notices(trigger, value) {
            return;
        }
        let wearer = character.wearer.clone();
        let position = character.rig.basis.import(character.root).w_axis.truncate();
        for sound in character.react(trigger, value) {
            self.audio.play(&sound, position, self.settings.volume);
        }
        if let (Wearer::Me, Some(client)) = (&wearer, &self.network.client) {
            client.react(trigger, value);
        }
        if !matches!(wearer, Wearer::Fixed(_)) {
            let twins = self.characters.iter_mut().filter(|(other, twin)| **other != id && twin.wearer == wearer);
            for (_, twin) in twins {
                if twin.notices(trigger, value) {
                    twin.react(trigger, value);
                }
            }
        }
    }

    pub fn draw_wheel(&mut self, size: u32, count: u32, chosen: Option<u32>, on: u64) -> &Image {
        let pixels = wheel::draw(size, count, chosen, on);
        let image = Image { pixels: pixels.as_ptr(), width: size, height: size };
        self.wheel = (pixels, image);
        &self.wheel.1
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
        let relay = Some(&self.settings.relay).filter(|relay| !relay.is_empty());
        self.network.client = relay.zip(me.as_ref()).map(|(relay, me)| Client::join(relay, me, sona_net::secret(&self.home)));
        self.network.me = me;
    }

    fn receive(&mut self, event: Event) {
        match event {
            Event::Status(status) => {
                self.network.status = Some(status);
                self.revision += 1;
            }
            Event::Wears { player, outfit } => {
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

    fn tell_my_outfit(&mut self) {
        let Some(client) = &self.network.client else { return };
        let (outfit, package) = match self.library.get(&self.settings.avatar) {
            Lookup::Loading => return,
            Lookup::Ready(loaded) if !self.settings.avatar.is_empty() => {
                // The first character added for the player is the body.
                let me =
                    self.characters.iter().filter(|(_, character)| character.wearer == Wearer::Me).min_by_key(|(id, _)| **id);
                let scale = me.and_then(|(_, me)| Some(me.dressed.as_ref()?.instance.scale)).unwrap_or(1.0);
                let toggles = my_toggles(&self.settings, &loaded.avatar);
                (Outfit { package: Some(loaded.hash.clone()), toggles, scale }, Some(loaded.package.clone()))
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
    fn notices(&mut self, trigger: Trigger, value: f32) -> bool {
        let before = self.states;
        if trigger.is_state() {
            let bit = 1 << trigger as u32;
            self.states = if value > 0.0 { before | bit } else { before & !bit };
        }
        !trigger.is_state() || self.states != before
    }

    /// Changes the look and returns the sounds that go with it.
    fn react(&mut self, trigger: Trigger, value: f32) -> Vec<Arc<[u8]>> {
        let Some(dressed) = &mut self.dressed else { return Vec::new() };
        let sounds = dressed.instance.trigger(trigger, value);
        sounds.iter().map(|sound| dressed.instance.avatar().sounds[sound].clone()).collect()
    }

    fn dress(&mut self, key: &str, loaded: &Loaded) {
        let mut instance = Instance::new(loaded.avatar.clone(), self.rig.clone());
        for state in Trigger::ALL.into_iter().filter(|trigger| self.states & 1 << *trigger as u32 != 0) {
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
            instance.scale = if fit { instance.game_scale() } else { 1.0 };
        }
    }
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

/// `SONA_HOME`, or the `Sona` folder in the user's application data.
pub fn default_home() -> Option<PathBuf> {
    std::env::var_os("SONA_HOME").map(PathBuf::from).or_else(|| Some(dirs::data_dir()?.join("Sona")))
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use glam::Vec3;
    use sona::{Basis, HUMAN_BONES};

    use super::*;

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
    fn rejects_settings_it_does_not_understand() {
        let home = tempfile::tempdir().unwrap();
        let mut host = Host::start(home.path().to_owned(), "minecraft").unwrap();
        assert!(host.change_settings(&json!({ "volume": "loud" })).is_err());
        assert_eq!(state(&mut host)["settings"]["volume"], json!(0.8f32));
    }
}
