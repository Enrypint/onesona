//! The C ABI that game mods call. See `docs/adding-a-game.md` for how a mod uses it.
//!
//! - Matrices are 16 floats, column by column, for column vectors. That is how JOML, OpenGL and Unity store them.
//! - Strings are UTF-8 and end with a zero byte. Structured data is JSON.
//! - Returned pointers stay valid until the next call for the same character, or the next call of the same function.
//! - Calls may come from any thread but run one at a time. None waits for an avatar to load or for the network.

// The rules above are the safety contract of every function.
#![allow(clippy::missing_safety_doc)]

mod audio;
mod host;
mod layout;
pub mod library;
pub mod settings;
mod view;
mod wheel;

use std::ffi::{CStr, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::ptr::null;
use std::sync::{Mutex, PoisonError};

use glam::{Mat3, Mat4};
use sona::{Basis, HUMAN_BONES, HumanBone, Rig, Stance, Trigger};

pub use host::default_home;
use host::{Host, Wearer};
use layout::Layout;
use view::{Frame, Image, Model};

/// Grows with every incompatible change. A mod checks it before anything else.
const VERSION: u32 = 1;

static HOST: Mutex<Option<Host>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub extern "C" fn sona_version() -> u32 {
    VERSION
}

/// Starts Sona for a game such as `minecraft`. `home` may be null for the default folder.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_start(game: *const c_char, home: *const c_char) -> bool {
    let home = if home.is_null() { host::default_home() } else { Some(PathBuf::from(unsafe { text(home) })) };
    let started = home.and_then(|home| Host::start(home, &unsafe { text(game) }).ok());
    let mut host = HOST.lock().unwrap_or_else(PoisonError::into_inner);
    *host = started;
    host.is_some()
}

#[unsafe(no_mangle)]
pub extern "C" fn sona_stop() {
    HOST.lock().unwrap_or_else(PoisonError::into_inner).take();
}

/// Call once per frame. The result changes when [`sona_state`] has news.
#[unsafe(no_mangle)]
pub extern "C" fn sona_tick() -> u32 {
    with(0, Host::tick)
}

/// JSON with the avatars, the settings, the worn avatar with its toggles, and the network status. Null before
/// [`sona_start`] and after [`sona_stop`].
#[unsafe(no_mangle)]
pub extern "C" fn sona_state() -> *const c_char {
    with(null(), |host| host.state().as_ptr())
}

/// Changes settings with a JSON merge patch such as `{"avatar": "dev.sona.pip"}`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_set(patch: *const c_char) -> bool {
    let patch = serde_json::from_str(&unsafe { text(patch) });
    with(false, |host| patch.is_ok_and(|patch| host.change_settings(&patch).is_ok()))
}

/// Switches a toggle of the worn avatar and remembers it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_toggle(name: *const c_char, on: bool) {
    let name = unsafe { text(name) };
    with((), |host| host.set_toggle(&name, on));
}

/// Dresses one character with these toggles, one bit each, until the settings change. For previews: nothing is saved or sent.
#[unsafe(no_mangle)]
pub extern "C" fn sona_try_on(character: u32, on: u64) {
    with((), |host| host.try_on(character, on));
}

/// Describes a skeleton of the game and returns its id.
///
/// `axes` holds the directions of the game's X, Y and Z axes as seen by an engine with Y up and characters facing +Z.
/// With `follow_joints` the avatar's joints sit where the game's do, so that hands reach what the game holds. Otherwise
/// the avatar keeps its own proportions. `rest` has one matrix per [`HumanBone`], relative to the character's feet; NaN
/// marks a bone the skeleton lacks.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_rig(axes: *const f32, meters_per_unit: f32, follow_joints: bool, rest: *const f32) -> u32 {
    let axes = Mat3::from_cols_array(unsafe { &*axes.cast() });
    let rest = unsafe { matrices(rest) }.map(|bone| bone.is_finite().then_some(bone));
    let mut rig = Rig::new(Basis { axes, meters_per_unit }, &rest);
    rig.follow_joints = follow_joints;
    with(u32::MAX, |host| host.add_rig(rig))
}

/// Adds a character and returns its id, or 0. `kind` is 0 for the local player, 1 for another player whose id is
/// `name`, and 2 for anything that wears the avatar with the id `name`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_add(rig: u32, kind: u32, name: *const c_char) -> u32 {
    let name = if name.is_null() { String::new() } else { unsafe { text(name) } };
    with(0, |host| {
        let wearer = match kind {
            0 => Wearer::Me,
            1 => Wearer::Player(host.pseudonym(&name)),
            _ => Wearer::Fixed(name),
        };
        host.add_character(rig, wearer).unwrap_or(0)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn sona_remove(character: u32) {
    with((), |host| host.remove_character(character));
}

/// Poses a character and returns what to draw, or null when the game should draw its own character.
///
/// `pose` has one matrix per [`HumanBone`], relative to the character's feet; with null the avatar moves by itself, as
/// [`sona_stance`] says. `root` places the character in the world.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_pose(character: u32, pose: *const f32, root: *const f32, dt: f32) -> *const Frame {
    let pose = (!pose.is_null()).then(|| unsafe { matrices(pose) });
    let root = unsafe { matrix(root) };
    with(null(), |host| host.pose(character, pose.as_ref(), root, dt).map_or(null(), |frame| frame))
}

/// Writes the vertices of the last [`sona_pose`] into the game's own buffer, moved by `transform`.
/// Returns false when they do not fit into `capacity` bytes. May be called several times per pose.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_write(
    character: u32,
    layout: *const Layout,
    transform: *const f32,
    out: *mut u8,
    capacity: usize,
) -> bool {
    let (layout, transform) = unsafe { (&*layout, matrix(transform)) };
    with(false, |host| unsafe { host.write(character, layout, transform, out, capacity) })
}

#[unsafe(no_mangle)]
pub extern "C" fn sona_model(character: u32) -> *const Model {
    with(null(), |host| host.model(character).map_or(null(), |model| model))
}

/// Writes where a bone is, relative to the character's feet, turned as far as it turned from the rest pose.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_bone(character: u32, bone: u32, matrix: *mut f32) -> bool {
    let place = with(None, |host| host.bone(character, *HumanBone::ALL.get(bone as usize)?));
    if let Some(place) = place {
        unsafe { *matrix.cast() = place.to_cols_array() };
    }
    place.is_some()
}

/// Says what a character does while [`sona_pose`] gets no pose: it stands, walks or runs at `speed` metres per second, or
/// falls. For characters whose skeleton is too unlike a human's to copy.
#[unsafe(no_mangle)]
pub extern "C" fn sona_stance(character: u32, speed: f32, airborne: bool) {
    with((), |host| host.set_stance(character, Stance { speed, airborne }));
}

/// Opens the mouth of a character as wide as they speak loud, from 0 to 1, until the next call. The relay does not carry this:
/// a game that plays the voices knows how loud they are.
#[unsafe(no_mangle)]
pub extern "C" fn sona_speak(character: u32, loudness: f32) {
    with((), |host| host.set_speech(character, loudness));
}

/// Finds the [`HumanBone`] that a bone of the game stands for by its name. Returns its index, or -1.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_guess_bone(name: *const c_char) -> i32 {
    HumanBone::guess(&unsafe { text(name) }).map_or(-1, |bone| bone as i32)
}

/// Reports an event or a state. For events `value` is the strength, damage being a share of full health.
/// For states it is 1 or 0. `trigger` follows the order of [`Trigger`].
#[unsafe(no_mangle)]
pub extern "C" fn sona_trigger(character: u32, trigger: u32, value: f32) {
    if let Some(&trigger) = Trigger::ALL.get(trigger as usize) {
        with((), |host| host.trigger(character, trigger, value));
    }
}

/// Draws the wheel of toggles as a square, white picture of `size` pixels: one arc per toggle, clockwise from the top. An arc is
/// solid when its bit in `on` is set and a thin line otherwise; the `chosen` one (-1 for none) stands out. The mod dims the game,
/// puts an avatar inside the ring, which ends at 0.6 of half the size, and the names outside, at 0.8. Draw it again only when
/// something changes.
#[unsafe(no_mangle)]
pub extern "C" fn sona_wheel(size: u32, count: u32, chosen: i32, on: u64) -> *const Image {
    with(null(), |host| host.draw_wheel(size, count, u32::try_from(chosen).ok(), on))
}

/// The toggle of the wheel at a point, or -1 in the middle, where letting go changes nothing. The point is measured from the
/// middle, right and down, in halves of the picture's size.
#[unsafe(no_mangle)]
pub extern "C" fn sona_wheel_at(count: u32, x: f32, y: f32) -> i32 {
    wheel::toggle_at(count, x, y).map_or(-1, |toggle| toggle as i32)
}

/// Tells where the camera is, for the direction and volume of sounds.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_listen(camera: *const f32) {
    let camera = unsafe { matrix(camera) };
    with((), |host| host.listen(camera));
}

/// Goes online. `player` is the local player's id, which other computers pass to [`sona_add`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_join(player: *const c_char) {
    let player = unsafe { text(player) };
    with((), |host| host.join(&player));
}

#[unsafe(no_mangle)]
pub extern "C" fn sona_leave() {
    with((), Host::leave);
}

/// Runs `action` on the started host. A bug in here must not take the game down, so panics end in `fallback`.
fn with<T>(fallback: T, action: impl FnOnce(&mut Host) -> T) -> T {
    let mut host = HOST.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(host) = host.as_mut() else { return fallback };
    catch_unwind(AssertUnwindSafe(|| action(host))).unwrap_or(fallback)
}

unsafe fn text(text: *const c_char) -> String {
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
}

unsafe fn matrix(matrix: *const f32) -> Mat4 {
    Mat4::from_cols_array(unsafe { &*matrix.cast() })
}

unsafe fn matrices(matrices: *const f32) -> [Mat4; HUMAN_BONES] {
    std::array::from_fn(|i| unsafe { matrix(matrices.add(i * 16)) })
}
