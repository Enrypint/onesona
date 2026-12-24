# Adding a game

A mod for a new game answers four questions: where the skeleton is, where to draw, what happened, and who is playing.
Everything else is in the library. Its functions are described in
[`crates/sona-native/src/lib.rs`](../crates/sona-native/src/lib.rs) and its structs in
[`view.rs`](../crates/sona-native/src/view.rs). There are declarations for [C#](../games/unity/Sona.Unity/Native.cs) and
[Java](../games/java/src/dev/sona/Library.java).

## 1. Start

```c
if (sona_version() != 1 || !sona_start("my-game", NULL)) return;   // play on without avatars
```

Describe the game's skeleton once. Give the directions of the game's axes, its unit, and the rest matrix of every human
bone it animates, relative to the character's feet. Mark missing bones with NaN.

```c
uint32_t rig = sona_rig(axes, meters_per_unit, false, rest);
uint32_t me = sona_add(rig, 0, NULL);
```

A character made of boxes needs only hips, head, upper arms and upper legs, with hanging arms in the rest pose. The
engine bends elbows and knees itself.

## 2. Draw

Call `sona_tick` once per frame, then for every character:

```c
const Frame *frame = sona_pose(me, pose, root, dt);
if (!frame) { draw_the_games_own_character(); return; }
```

- When `frame->model` changes, fetch `sona_model` and upload its indices, materials and images.
- Upload `frame->vertices`: position, normal and texture coordinates, 32 bytes each. If the game has its own vertex
  layout, `sona_write` fills its buffer directly.
- Draw the entries of `frame->draws` whose `views` contain the current view: 1 for the whole avatar, 2 for first person
  without the head, 4 for the arms alone, 8 and 16 for the left and the right arm.
- Put held items at `sona_bone`.

## 3. Report

```c
sona_trigger(me, DAMAGED, damage / max_health);
sona_trigger(me, DEAD, 1);   // and 0 after the respawn; repeating a state is fine
```

`DAMAGED` and `DEAD` are positions in [`Trigger`](../crates/sona/src/manifest.rs), 0 and 4. The library plays the sounds and
changes the look. Tell it where the camera is with `sona_listen`.

## 4. Join

```c
sona_join(my_id);
uint32_t friend = sona_add(rig, 1, their_id);
```

An id only has to be the same on every computer, for example a Steam id. The library hashes it.

## Menus

`sona_state` returns JSON with the avatars, the settings and the toggles. `sona_set` and `sona_toggle` change them. For a
preview, add a character of kind 2 with the avatar's id and pose it with `NULL`.

A menu should look like it came with the game: use its own widgets, fonts and sounds.

## Installing

Describe the game in `games/<game>/install.json`, and the program [Onesona](../app#a-new-game) finds it and installs the mod. The
archive for it comes from `package.ps1`.

## Rules

- When anything fails, the game's own character appears. A mod never blocks the game or shows an error dialog.
- A mod has no avatar logic. If two mods need the same code, it belongs in the engine.
