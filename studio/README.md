# Sona Studio

The editor for avatars. It turns a `.vrm` or `.glb` model into a `.sona` package and shows it with the same engine the
games use. It is a static page and uploads nothing.

The pages of the desktop program Onesona live here too, because its avatars are edited with the same panels. The program itself
is in [`app/`](../app).

## Run it

You need Node.js 22.12 or newer and Rust 1.91 or newer:

```sh
rustup target add wasm32-unknown-unknown
npm install
npm run dev
```

The first run also compiles the `wasm-bindgen` tool, which takes a few minutes.

| Command | What it does |
|---|---|
| `npm run dev` | Builds the engine and serves the page. Run it again after a change in Rust. |
| `npm run build` | Writes the finished page to `dist/`. Any web server can host it. |
| `npm run build:app` | Writes the pages of the desktop program to `build/app/`. |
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
| `src/samples.ts` | The sample avatars from `avatars/`. |
| `src/words.svelte.ts` | `t('English text')`, the words of the page in the player's language. |
| `src/russian.ts` | The Russian words. A missing one does not compile. |
| `src/ui/` | One component for each thing on the screen. |
| `src/desktop/` | The desktop program's pages: games, avatars, settings. `computer.ts` is the only file that talks to Rust. |

`index.html` starts the website and `app.html` the desktop program.
