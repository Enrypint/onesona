// The avatar being edited, and how it turns into files and back.
import { complete, difference, Package, type Manifest, type Patch, type Toggle } from './engine';
import { t } from './words.svelte';

/** Names of the games by their id, as the installer describes them. */
const described = import.meta.glob<string>('../../games/*/install.json', { eager: true, import: 'name' });
export const GAMES = Object.fromEntries(Object.entries(described).map(([path, name]) => [path.split('/').at(-2)!, name]));
export type Game = string;
export const gameIds = Object.keys(GAMES);

export type Files = Record<string, Uint8Array>;

/** Never changed in place, so that undo can keep old versions. */
export interface Doc {
  manifest: Manifest;
  games: Partial<Record<Game, Patch>>;
  /** Models, sounds and whatever else is in the package. */
  files: Files;
}

/** A model that the program has opened. */
export interface NewModel {
  /** The name of its file. */
  name: string;
  bytes: Uint8Array;
  /** What its names do not tell about its bones. */
  bones?: Manifest['bones'];
}

const KINDS = ['props', 'springs', 'colliders', 'toggles', 'reactions'] as const;
export type Kind = (typeof KINDS)[number];
/** What the author changes about things in the model. These have no list of their own. */
const CHANGES = ['parts', 'materials'] as const;
export type Change = (typeof CHANGES)[number];
const ALL = [...CHANGES, ...KINDS];
export const isKind = (name: string): name is Kind => KINDS.some((kind) => kind === name);
export type Entry<K extends Kind | Change> = Manifest[K][string];

/** A new entry with the engine's defaults. */
export const blank = <K extends Kind | Change>(kind: K): Entry<K> =>
  complete({ [kind]: { new: kind === 'reactions' ? { on: 'damaged' } : {} } })[kind].new as Entry<K>;

const text = (value: unknown) => new TextEncoder().encode(JSON.stringify(value, null, 2) + '\n');
const parse = (path: string, bytes: Uint8Array) => {
  try {
    return JSON.parse(new TextDecoder().decode(bytes));
  } catch (error) {
    throw new Error(`${path} is not valid JSON: ${(error as Error).message}`);
  }
};

/** Replaces errors of the libraries for file formats, which speak to programmers. The engine's own sentences stay. */
function inPlainWords<T>(read: () => T, failure: string): T {
  try {
    return read();
  } catch (error) {
    throw /^(the|a|textures|sona\.json) /.test((error as Error).message) ? error : new Error(failure);
  }
}

/** Reads an unpacked package. */
export function fromFiles(files: Files): Doc {
  const { 'sona.json': written, ...rest } = files;
  if (!written) throw new Error('It is not a .sona package, or it is damaged.');
  const doc: Doc = { manifest: complete(parse('sona.json', written)), games: {}, files: rest };
  for (const game of gameIds) {
    const path = `games/${game}.json`;
    if (path in rest) {
      doc.games[game] = parse(path, rest[path]!);
      seenBy(doc, game);
      delete rest[path];
    }
  }
  return doc;
}

/** An entry as an author would write it, without what has its default value anyway. */
export function compact<K extends Kind | Change>(kind: K, entry: Entry<K>): Patch {
  const changes = difference(blank(kind), entry);
  return kind === 'reactions' ? { on: (entry as Entry<'reactions'>).on, ...changes } : changes;
}

/** The patch that makes `edited` out of the common manifest. */
export function changes(common: Manifest, edited: Manifest): Patch {
  const patch = difference(common, edited);
  for (const kind of ALL) {
    const entries = (patch[kind] ?? {}) as Patch;
    const added = Object.keys(entries).filter((name) => !(name in common[kind]));
    for (const name of added) entries[name] = compact(kind, edited[kind][name]!);
  }
  return patch;
}

/** The files as an author would write them. */
export function toFiles(doc: Doc): Files {
  const manifest: Record<string, unknown> = { ...doc.manifest };
  for (const kind of ALL) {
    const entries = Object.entries(doc.manifest[kind]).map(([name, entry]) => [name, compact(kind, entry)]);
    if (entries.length) manifest[kind] = Object.fromEntries(entries);
    else delete manifest[kind];
  }
  const games = Object.entries(doc.games).map(([game, patch]) => [`games/${game}.json`, text(patch)]);
  return { ...doc.files, 'sona.json': text(manifest), ...Object.fromEntries(games) };
}

export function unpack(bytes: Uint8Array): Files {
  const zip = inPlainWords(() => Package.unzip(bytes), 'It is not a .sona package, or it is damaged.');
  const files = Object.fromEntries(zip.paths().map((path) => [path, zip.read(path)]));
  zip.free();
  return files;
}

export function pack(doc: Doc): Uint8Array {
  const zip = new Package();
  for (const [path, bytes] of Object.entries(toFiles(doc))) zip.write(path, bytes);
  const bytes = zip.zip();
  zip.free();
  return bytes;
}

/** The manifest as a game sees it. */
export const seenBy = (doc: Doc, game: Game | '') =>
  game && doc.games[game] ? complete(doc.manifest, doc.games[game]) : doc.manifest;

/** Drops the files that nothing refers to since the last edit. */
export function withoutOrphans(before: Doc, after: Doc): Doc {
  const mentions = (doc: Doc, path: string) => JSON.stringify([doc.manifest, doc.games]).includes(JSON.stringify(path));
  const files = Object.entries(after.files).filter(([path]) => mentions(after, path) || !mentions(before, path));
  return { ...after, files: Object.fromEntries(files) };
}

/** Gives an entry another name wherever it is mentioned, or takes the mentions away. */
export function mention(manifest: Manifest, kind: Kind, from: string, to?: string) {
  const change = (names: string[]) => names.flatMap((name) => (name !== from ? name : to === undefined ? [] : to));
  if (kind === 'colliders') for (const spring of Object.values(manifest.springs)) spring.colliders = change(spring.colliders);
  if (kind !== 'props') return;
  // To the engine, a prop is a part as well.
  const { [from]: part, ...parts } = manifest.parts;
  manifest.parts = part && to !== undefined ? { ...parts, [to]: part } : parts;
  for (const look of [...Object.values(manifest.toggles), ...Object.values(manifest.reactions)]) {
    [look.show, look.hide] = [change(look.show), change(look.hide)];
  }
}

/** The name that the program gives to the faces of a model speaks the language of the player. */
export const groupName = (group: string) => (group === 'Emotions' ? t('Emotions') : group);

/** What to switch for a toggle: itself, and the others of its group when it goes on. */
export function switched(toggles: Record<string, Pick<Toggle, 'group'>>, name: string, on: boolean): Record<string, boolean> {
  const group = on ? toggles[name]?.group : '';
  const others = Object.keys(toggles).filter((other) => other !== name && group && toggles[other]!.group === group);
  return { ...Object.fromEntries(others.map((other) => [other, false])), [name]: on };
}

/** Whether a patch says something about the setting at `path`. */
export function touches(patch: unknown, path: string[]): boolean {
  if (!path.length) return patch !== undefined;
  const [key, ...rest] = path as [string, ...string[]];
  if (!isObject(patch) || !Object.hasOwn(patch, key)) return false;
  return patch[key] === null || !isObject(patch[key]) || touches(patch[key], rest);
}

/** A patch that no longer says anything about the setting at `path`. */
export function without(patch: Patch, [key, ...rest]: string[]): Patch {
  const { [key!]: value, ...others } = patch;
  const left = rest.length && isObject(value) ? without(value, rest) : {};
  return Object.keys(left).length ? { ...patch, [key!]: left } : others;
}

const isObject = (value: unknown): value is Patch => typeof value === 'object' && value !== null && !Array.isArray(value);

/** Puts a changed copy of `record` together, with keys in the order of `names`. */
export const reordered = <T>(record: Record<string, T>, names: string[]): Record<string, T> =>
  Object.fromEntries(names.map((name) => [name, record[name]!]));

/** `name`, or `name 2`, `name 3` when it is taken. */
export function unusedName(name: string, taken: object): string {
  for (let i = 1; ; i++) {
    const candidate = i === 1 ? name : `${name} ${i}`;
    if (!Object.hasOwn(taken, candidate)) return candidate;
  }
}
