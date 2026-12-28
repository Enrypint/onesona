import { mockIPC } from '@tauri-apps/api/mocks';
import { beforeAll, beforeEach, expect, test } from 'vitest';
import { chosen } from '../src/desktop/chosen.svelte';
import type { Game, Loader } from '../src/desktop/computer';
import { games, title } from '../src/desktop/installing.svelte';
import { russian } from '../src/russian';
import { language, t, translated } from '../src/words.svelte';

const loader = (name: string, size: number, version = '1'): Loader => ({ name, version, page: '', state: 'missing', found: null, size, sharedWith: [] });
const game = (id: string, more: Partial<Game> = {}): Game => ({
  id,
  name: id,
  folder: `C:/${id}`,
  store: 'steam',
  state: 'without',
  need: null,
  loaders: [],
  isRunning: false,
  isWritable: true,
  wasAllowed: false,
  foreign: [],
  tooOld: null,
  leaves: [],
  builds: false,
  onlyBuilds: false,
  isOff: false,
  open: { en: '', ru: '' },
  note: null,
  options: {},
  ...more,
});

let list: Game[];
let calls: string[];

beforeAll(() => {
  // The mock looks for the window of a page.
  Object.assign(globalThis, { window: globalThis });
  mockIPC((command, args) => {
    const { id } = args as { id: string };
    if (command === 'games') return list;
    calls.push(`${command} ${id}`);
    if (id === 'stuck') throw { kind: 'running' };
    list = list.map((game) => (game.id === id ? { ...game, state: 'ready' } : game));
  });
});

beforeEach(async () => {
  calls = [];
  list = [
    game('one', { loaders: [loader('Loader', 20)] }),
    game('stuck', { loaders: [loader('Loader', 20), loader('Other', 5)] }),
    game('two', { state: 'old', loaders: [loader('Loader', 30, '2')] }),
    game('closed', { isWritable: false }),
    game('open', { isRunning: true }),
    game('doll', { builds: true, onlyBuilds: true }),
    game('ready', { state: 'ready' }),
    game('fresh', { need: 'start' }),
    game('gone', { state: 'notFound', folder: null }),
  ];
  await games.look();
});

test('counts what one press can do and downloads each loader once', () => {
  expect(games.waiting.map((game) => game.id)).toEqual(['one', 'stuck', 'two']);
  expect(games.downloads(games.waiting).map(title)).toEqual(['Loader 1', 'Other 1', 'Loader 2']);
  expect(games.found).toHaveLength(8);
});

test('goes on with the next game when one fails', async () => {
  const work = games.install(games.waiting);
  expect(games.queue).toEqual(['one', 'stuck', 'two']);
  await work;
  expect(calls).toEqual(['install one', 'install stuck', 'install two']);
  expect(games.troubles).toEqual({ stuck: { kind: 'running' } });
  expect(games.having.map((game) => game.id)).toEqual(['one', 'two', 'ready']);
  expect(games.queue).toEqual([]);
});

test('renews mods by itself when nothing is in the way', async () => {
  const old = (id: string, more: Partial<Game> = {}) => game(id, { state: 'old', ...more });
  // An update of a game took out the line that leads to the avatars built for it. Other broken mods wait for the player.
  const [forgetful, broken] = [game('forgetful', { state: 'broken', builds: true, onlyBuilds: true }), game('broken', { state: 'broken' })];
  list = [old('plain'), old('playing', { isRunning: true }), old('strange', { foreign: ['x.dll'] }), old('large', { loaders: [loader('Loader', 20)] }), forgetful, broken, game('without')];
  await games.renew();
  expect(calls).toEqual(['install plain', 'install forgetful']);
  expect(games.list!.filter((game) => games.renews(game)).map((game) => game.id)).toEqual(['playing']);

  // Closed, but its files are still open for a moment.
  list = [old('stuck')];
  await games.renew();
  expect([games.troubles, games.renews(games.list![0]!)]).toEqual([{}, true]);
  chosen.asksForUpdates = false;
  expect(games.renews(games.list![0]!)).toBe(false);
  chosen.asksForUpdates = null;
});

test('stops after the running one when cancelled', async () => {
  const work = games.install(games.waiting);
  games.cancel();
  await work;
  expect(calls.filter((call) => call.startsWith('install'))).toEqual(['install one']);
});

test('knows the Russian words for what the converters say', () => {
  const lists = import.meta.glob<Record<string, { name: string }>>('../../games/*/characters.json', { eager: true, import: 'default' });
  const names = Object.values(lists).flatMap((list) => Object.values(list).map(({ name }) => name));
  const code = Object.values(import.meta.glob<string>('../../games/*/converter/src/lib.rs', { eager: true, query: 'raw', import: 'default' }));
  const help = code.flatMap((text) => /compiler_help: ("(?:[^"\\]|\\.)*")/.exec(text)?.[1] ?? []).map((text) => JSON.parse(text) as string);
  expect([names.length, help.length]).toEqual([22, 4]);
  expect([...names, ...help].filter((words) => !Object.hasOwn(russian, words))).toEqual([]);
});

test('speaks Russian, also for the engine', () => {
  language.chosen = 'ru';
  expect(t('Update all ({count})', { count: 3 })).toBe('Обновить все (3)');
  expect(translated('No part is named “Cape”. Remove it or choose another.')).toBe('Нет части «Cape». Уберите её или выберите другую.');
  expect(translated('The avatar has too many bones, the limit is 10,000')).toBe('Для аватара слишком много: кости. Предел: 10,000');
  expect(translated('Portal 2 needs Valve\'s model compiler, studiomdl.exe. Something new.')).toBe(
    'Для Portal 2 нужен компилятор моделей от Valve, studiomdl.exe. Something new.',
  );
  expect(translated('Something new.')).toBe('Something new.');
  language.chosen = 'en';
  expect(translated('No part is named “Cape”. Remove it or choose another.')).toBe('No part is named “Cape”. Remove it or choose another.');
});
