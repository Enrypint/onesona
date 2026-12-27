// Builds crates/sona-wasm into build/engine. The first run also installs the wasm-bindgen that Cargo.lock asks for.
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const target = process.env.CARGO_TARGET_DIR ?? `${root}target`;
// wasm-bindgen reads a section that stripping would remove.
const env = { ...process.env, CARGO_PROFILE_RELEASE_STRIP: 'debuginfo' };
function run(command, ...args) {
  const { status, error } = spawnSync(command, args, { cwd: root, stdio: 'inherit', env });
  if (error) console.error(`Could not start ${command}. Is Rust installed?`);
  if (status !== 0) process.exit(1);
}

const version = readFileSync(`${root}Cargo.lock`, 'utf8').match(/name = "wasm-bindgen"\r?\nversion = "(.+)"/)[1];
const tools = `${target}/wasm-bindgen-${version}`;
const bindgen = `${tools}/bin/wasm-bindgen${process.platform === 'win32' ? '.exe' : ''}`;
// The cache on GitHub keeps the folder without the program.
if (!existsSync(bindgen)) run('cargo', 'install', '--locked', '--force', 'wasm-bindgen-cli', '--version', version, '--root', tools);
run('cargo', 'build', '--release', '--package', 'sona-wasm', '--target', 'wasm32-unknown-unknown');
const wasm = `${target}/wasm32-unknown-unknown/release/sona_wasm.wasm`;
run(bindgen, wasm, '--target', 'web', '--remove-name-section', '--out-dir', 'studio/build/engine');
