import { readFileSync } from 'node:fs';
import { mockIPC } from '@tauri-apps/api/mocks';
import { beforeAll, beforeEach, expect, test, vi } from 'vitest';
import type { Cast, Entry, Settings, Wish, Worn } from '../src/desktop/computer';
import { init } from '../src/engine';
import { page } from './page.svelte';

let building: typeof import('../src/desktop/building.svelte').building;
let library: typeof import('../src/desktop/library.svelte').library;

const toggle = (on: boolean, group = '') => ({ on, group }) as Entry['toggles'][string];
const entry = (name: string, toggles: Entry['toggles'] = {}): Entry => ({ file: `${name}.sona`, id: name, name, authors: [], toggles, stamp: '1', error: null });

let cast: Cast;
let isRunning: boolean;
let built: Record<string, Worn>;
/** Every wish that was built. */
let wishes: Record<string, Wish>;
let calls: string[];

beforeAll(async () => {
  await init({ module_or_path: readFileSync('build/engine/sona_wasm_bg.wasm') });
  ({ building } = await import('../src/desktop/building.svelte'));
  ({ library } = await import('../src/desktop/library.svelte'));
  Object.assign(globalThis, { window: globalThis, localStorage: { getItem: () => null, setItem: () => {} } });
  mockIPC((command, args) => {
    const { character, characters, wish } = args as { character: string; characters: string[]; wish: Wish };
    if (command === 'games') return [];
    if (command === 'cast') return structuredClone(cast);
    if (command === 'build') {
      calls.push(`${character}: ${wish.name}`);
      if (character === 'viscous') throw { kind: 'failed', what: 'Deadlock', reason: 'no bones' };
      wishes[character] = wish;
      built[character] = { file: wish.file, name: wish.name, stamp: wish.stamp };
      cast.waiting = Object.keys(built);
    }
    if (command === 'install_builds') {
      if (isRunning) throw { kind: 'running' };
      Object.assign(cast.worn, built);
      [built, cast.waiting] = [{}, []];
      return {};
    }
    if (command === 'take_out') characters.forEach((id) => delete cast.worn[id]);
  });
}, 60_000);

beforeEach(() => {
  const characters = ['billy', 'haze', 'viscous', 'vyper'].map((id) => ({ id, name: id }));
  cast = { characters, worn: {}, outdated: [], waiting: [], strays: [], hasPictures: false, programs: [], help: null, isInSteam: false };
  [isRunning, built, wishes, calls] = [false, {}, {}, []];
  library.settings = { avatar: 'Pip', bodies: { Pip: { head: 1.5, swing: 0 } }, toggles: { Pip: { Hat: false } }, maxTexture: 1024 } as unknown as Settings;
  library.list = [entry('Pip', { Hat: toggle(true), Red: toggle(true, 'Coat'), Blue: toggle(false, 'Coat') }), entry('Rusk')];
});

const idle = (work: ReturnType<typeof building>) => vi.waitUntil(() => !work.queue.length);

test('gives several characters several avatars, one after the other', async () => {
  const work = building('several');
  await work.look();
  work.choose('haze');
  work.include('billy');
  work.dress('Pip.sona');
  work.add();
  // The next ones are chosen while the first are being built.
  work.choose('vyper');
  work.dress('Rusk.sona');
  work.add();
  expect(work.queue.map(({ character }) => character)).toEqual(['haze', 'billy', 'vyper']);
  await idle(work);
  expect(calls).toEqual(['haze: Pip', 'billy: Pip', 'vyper: Rusk']);
  // As it is dressed on the page with the avatars.
  expect(wishes.haze).toMatchObject({ toggles: ['Red'], options: { head: 1.5, swing: false } });

  // Whoever is chosen again shows its avatar, and only chosen ones go.
  work.choose('billy');
  expect(work.entry!.name).toBe('Pip');
  work.include('haze');
  await work.takeOut();
  expect(Object.keys(work.cast!.worn)).toEqual(['vyper']);
});

test('goes on after a failure and takes a changed wish', async () => {
  const work = building('failure');
  await work.look();
  work.chosen = ['viscous', 'haze'];
  work.dress('Pip.sona');
  work.add();
  work.choose('haze');
  work.dress('Rusk.sona');
  work.add();
  await idle(work);
  expect(calls).toEqual(['viscous: Pip', 'haze: Rusk']);
  expect(work.failures).toEqual({ viscous: { kind: 'failed', what: 'Deadlock', reason: 'no bones' } });
  expect(Object.keys(work.cast!.worn)).toEqual(['haze']);
});

test('waits until the game is closed', async () => {
  vi.useFakeTimers();
  const work = building('running');
  await work.look();
  isRunning = true;
  work.choose('haze');
  work.add();
  await vi.advanceTimersByTimeAsync(20_000);
  expect([work.cast!.waiting, Object.keys(work.cast!.worn), work.trouble]).toEqual([['haze'], [], undefined]);
  isRunning = false;
  await vi.advanceTimersByTimeAsync(5000);
  expect([work.cast!.waiting, Object.keys(work.cast!.worn)]).toEqual([[], ['haze']]);
  vi.useRealTimers();
});

test('builds again what changed', async () => {
  const work = building('outdated');
  const worn = (name: string) => ({ file: `${name}.sona`, name, stamp: '1' });
  cast.worn = { haze: worn('Pip'), billy: worn('Rusk'), vyper: worn('Deleted'), viscous: null };
  cast.outdated = ['billy'];
  await work.look();
  expect(work.outdated).toEqual(['billy']);
  library.list = [{ ...library.list![0]!, stamp: '2' }, library.list![1]!];
  expect(work.outdated).toEqual(['haze', 'billy']);
  cast.outdated = [];
  work.renew();
  await idle(work);
  expect(calls).toEqual(['haze: Pip', 'billy: Rusk']);
  expect(work.cast!.worn.haze).toEqual({ ...worn('Pip'), stamp: '2' });
  expect(work.outdated).toEqual([]);
});

test('shows the characters to a page that comes after one that was left too early', async () => {
  const visit = () => page(() => building('left'), (work) => work.characters.length);
  const first = visit();
  await vi.waitFor(() => expect(first.seen).toBe(0));
  first.leave();
  await building('left').look();
  const second = visit();
  await vi.waitFor(() => expect(second.seen).toBe(4));
  cast.characters = cast.characters.slice(1);
  await building('left').look();
  await vi.waitFor(() => expect(second.seen).toBe(3));
  second.leave();
});
