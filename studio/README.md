# The pages of Onesona

The window of the desktop program in [`app/`](../app): the games, the avatars, the settings, and the editor that turns a `.vrm` or
`.glb` model into a `.sona` package. It shows avatars with the same engine that the games use.

## Run it

You need Node.js 22.12 or newer and Rust 1.93 or newer:

```sh
rustup target add wasm32-unknown-unknown
npm install
npm run dev
```

Then run `cargo run` in `app`. Its window loads the pages from here and follows every change. The first run also compiles the
`wasm-bindgen` tool, which takes a few minutes.

| Command | What it does |
|---|---|
| `npm run dev` | Builds the engine and serves the pages. Run it again after a change in Rust. |
| `npm run build` | Writes the finished pages to `build/app/`, where the program takes them from. |
| `npm run check` | Checks types and runs the tests. |

## Where things are

| File | What it is |
|---|---|
| `src/engine.ts` | The engine's functions and the types of the JSON it speaks. |
| `src/document.ts` | The avatar being edited: files in, files out, changes for one game. |
| `src/studio.svelte.ts` | What the panels share: the document with undo, the selection, the state of the preview. |
| `src/avatar.ts` | The avatar as the engine built it, and what is wrong with it. |
| `src/stage.ts` | The viewport. It draws the engine's vertices with three.js. |
| `src/poses.ts` | The test poses, made the way a game would report them. |
| `src/words.svelte.ts` | `t('English text')`, the words of the window in the player's language. |
| `src/russian.ts` | The Russian words. A missing one does not compile. |
| `src/ui/` | The editor and the widgets, one component for each thing on the screen. |
| `src/desktop/` | The pages: games, avatars, settings. `computer.ts` is the only file that talks to Rust. |
