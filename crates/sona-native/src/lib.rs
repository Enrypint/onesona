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
mod microphone;
pub mod settings;
mod view;
mod wheel;

use std::ffi::{CStr, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::ptr::null;
use std::sync::{Mutex, PoisonError};

use glam::{Mat3, Mat4, Vec3};
use sona::instance::Mood;
use sona::{Basis, HUMAN_BONES, HumanBone, Posture, Rig, Stance, Trigger};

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

/// JSON with the avatars, the settings, the worn avatar with its toggles, the network status, and in `audience` who sees the
/// avatar: `everybody`, `friends`, `nobody`, or `private` for one that stays on this computer. `wheel` has everything that
/// [`sona_wheel_open`] offers, for games with a menu of their own for that. `deaf` means that the player wants the microphone to
/// move the mouth, but there is none. Null before [`sona_start`] and after [`sona_stop`].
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

/// Plays a reaction of the worn avatar as if its event had happened, or starts and ends its state. Others see it, too.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_play(name: *const c_char) {
    let name = unsafe { text(name) };
    with((), |host| host.play_by_name(&name));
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
    (rig.follow_joints, rig.own_hands) = (follow_joints, follow_joints);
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
/// `pose` has one matrix per [`HumanBone`], relative to the character's feet. A bone with NaN moves by itself, as [`sona_stance`]
/// says, and with null all of them do. `root` places the character in the world.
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

/// Writes for each of `count` vertices how much of it hangs on some bones, from 0 to 255. `bones` has a 1 for each of them, counted
/// as in [`HumanBone`], and the bit 63 stands for a tail. For a flat game, which shows its characters as pictures of limbs. It stays
/// the same until `model` in [`Frame`] changes. Returns false when the avatar has another number of vertices.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_shares(character: u32, bones: u64, out: *mut u8, count: usize) -> bool {
    let out = unsafe { std::slice::from_raw_parts_mut(out, count) };
    with(false, |host| host.shares(character, bones, out))
}

/// Writes the way from the joint of the head to the eyes while the avatar looks ahead, as three numbers. A camera in first person
/// belongs there.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_eyes(character: u32, way: *mut f32) -> bool {
    let eyes = with(None, |host| host.eyes(character));
    if let Some(eyes) = eyes {
        unsafe { *way.cast() = eyes.to_array() };
    }
    eyes.is_some()
}

/// The same for the place from where the avatar sees its own muzzle, which the entries of `Frame::draws` with 64 in `views` show. The
/// fourth number is how far the tip of it is below the horizon there, in radians. Returns false for a flat face.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_muzzle(character: u32, sight: *mut f32) -> bool {
    let muzzle = with(None, |host| host.muzzle(character));
    if let Some((eyes, dip)) = muzzle {
        unsafe { *sight.cast() = eyes.extend(dip).to_array() };
    }
    muzzle.is_some()
}

/// Says what a character does with the bones that [`sona_pose`] leaves to it: it stands, walks or runs at `speed` metres per
/// second. `posture` follows the order of [`Posture`]. For characters whose skeleton is too unlike a human's to copy.
#[unsafe(no_mangle)]
pub extern "C" fn sona_stance(character: u32, speed: f32, posture: u32) {
    let posture = Posture::ALL.get(posture as usize).copied().unwrap_or_default();
    with((), |host| host.set_stance(character, Stance { speed, posture }));
}

/// Opens the mouth of a character as wide as they speak loud, from 0 to 1, until the next call. The relay does not carry this:
/// a game that plays the voices knows how loud they are.
#[unsafe(no_mangle)]
pub extern "C" fn sona_speak(character: u32, loudness: f32) {
    with((), |host| host.set_speech(character, loudness));
}

/// Says what the face of a character shows in the order of [`Mood`], for as long as neither the player nor a reaction chose another
/// face. The relay does not carry this.
#[unsafe(no_mangle)]
pub extern "C" fn sona_feel(character: u32, mood: u32) {
    let mood = Mood::ALL.get(mood as usize).copied().unwrap_or_default();
    with((), |host| host.set_mood(character, mood));
}

/// Lets a character hold a pose for a picture, such as somebody who sits by a fire, instead of the one of [`sona_pose`]. `pose` is JSON
/// as [`sona::strike::Strike`] describes it, and hands and feet find their places with any proportions. The ground is at 0. Null ends
/// the pose. Returns false for a description that makes no sense.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_strike(character: u32, pose: *const c_char) -> bool {
    let strike = if pose.is_null() { None } else { Some(serde_json::from_str(&unsafe { text(pose) })) };
    let Ok(strike) = strike.transpose() else { return false };
    with((), |host| host.set_strike(character, strike));
    true
}

/// Says where a tail goes where it begins and where it ends, as two directions of three numbers each in the character's space. For
/// somebody who sits for a picture. With null it goes where it does at rest.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sona_tail(character: u32, ways: *const f32) {
    let ways = (!ways.is_null()).then(|| unsafe { *ways.cast::<[Vec3; 2]>() });
    with((), |host| host.set_tail(character, ways));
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

/// Opens the wheel, on which the player switches toggles and plays reactions. Returns false if the avatar has none.
///
/// The key opens it. While it is open, call [`sona_wheel_point`] every frame, [`sona_wheel_press`] for a click,
/// [`sona_wheel_back`] for a right click, [`sona_wheel_turn`] for the mouse wheel, and [`sona_wheel_release`] when the player lets
/// go of the key. The mod dims the game, puts an avatar into the ring, which ends at 0.6 of half the size of the picture, and the
/// names outside, at 0.8.
#[unsafe(no_mangle)]
pub extern "C" fn sona_wheel_open() -> bool {
    with(false, Host::open_wheel)
}

/// Says where the player points, measured from the middle, right and down, in halves of the picture's size. The result changes
/// when [`sona_wheel_view`] and [`sona_wheel_picture`] have news.
#[unsafe(no_mangle)]
pub extern "C" fn sona_wheel_point(x: f32, y: f32) -> u32 {
    with(0, |host| host.point_at_wheel(x, y))
}

/// JSON with the `places` on the ring, clockwise from the top, the `chosen` one or -1, and its `effect`: `on`, `off`, `play`,
/// `open`, `back`, `more` or `none`. The `kind` of a place is `toggle`, `reaction`, `group`, `reactions`, `back` or `more`, and the
/// last three have no name of their own. `title` is the opened group. While `held` and not `acted`, letting go does the same as a
/// click.
#[unsafe(no_mangle)]
pub extern "C" fn sona_wheel_view() -> *const c_char {
    with(null(), |host| host.wheel_view().as_ptr())
}

/// The ring as a square, white picture of `size` pixels: one arc per place, solid when it is on and a thin line otherwise. The
/// chosen one stands out.
#[unsafe(no_mangle)]
pub extern "C" fn sona_wheel_picture(size: u32) -> *const Image {
    with(null(), |host| host.draw_wheel(size).map_or(null(), |image| image))
}

/// Dresses a character as the avatar would look after a click, and after one as it looks now, until the player points at something
/// else. For the avatar in the ring: nothing is saved or sent.
#[unsafe(no_mangle)]
pub extern "C" fn sona_wheel_try_on(character: u32) {
    with((), |host| host.try_on(character));
}

#[unsafe(no_mangle)]
pub extern "C" fn sona_wheel_press() {
    with((), Host::press_wheel);
}

/// Leaves an opened group. Returns false when there is none, and the wheel may close.
#[unsafe(no_mangle)]
pub extern "C" fn sona_wheel_back() -> bool {
    with(false, Host::back_on_wheel)
}

#[unsafe(no_mangle)]
pub extern "C" fn sona_wheel_turn(pages: i32) {
    with((), |host| host.turn_wheel(pages));
}

/// The player let go of the key. Returns whether the wheel stays open, as it does after a short press. The key closes it then.
#[unsafe(no_mangle)]
pub extern "C" fn sona_wheel_release() -> bool {
    with(false, Host::release_wheel)
}

#[unsafe(no_mangle)]
pub extern "C" fn sona_wheel_close() {
    with((), Host::close_wheel);
}

/// Tells where the camera is, for the direction and volume of sounds, and for what metal mirrors.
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
