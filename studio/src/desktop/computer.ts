// What the program can do on this computer. The work is in app/window/src.
import { Channel, invoke } from '@tauri-apps/api/core';
import type { Toggle } from '../engine';

export interface Text {
  en: string;
  ru: string;
}

export interface Game {
  id: string;
  name: string;
  folder: string | null;
  store: 'steam' | 'gog' | 'epic' | 'windows' | 'usual' | 'named' | null;
  state: 'notFound' | 'without' | 'ready' | 'old' | 'broken';
  need: Need | null;
  loaders: Loader[];
  isRunning: boolean;
  isWritable: boolean;
  /** Whether this program got the player the right to write into the folder. */
  wasAllowed: boolean;
  /** Files of somebody else that an installation would replace. */
  foreign: string[];
  /** The version of the game and the one the mod was made for. */
  tooOld: [found: string, madeFor: string] | null;
  leaves: string[];
  builds: boolean;
  /** Nothing has to be installed. Avatars that were built for the game are all there is. */
  onlyBuilds: boolean;
  /** The player switched these avatars off. */
  isOff: boolean;
  open: Text;
  note: Text | null;
  /** The options of the mod that can also be changed here, with what they are at first. */
  options: Options;
}

/** What the player has to do before the mod can go into a game on Linux. `windows` means that nothing helps. */
export type Need = 'windows' | 'proton' | 'noProton' | 'start' | 'steam';

export interface Options {
  firstPerson?: 'body' | 'arms';
  animations?: 'game' | 'own';
  headItems?: boolean;
  armour?: boolean;
  items?: boolean;
  /** Keep runs with an avatar off the leaderboards. */
  holdScore?: boolean;
  doll?: boolean;
  dollCorner?: 'topLeft' | 'topRight' | 'bottomLeft' | 'bottomRight';
  /** In percent of the screen's height. */
  dollSize?: number;
}

export interface Loader {
  name: string;
  version: string;
  page: string;
  state: 'missing' | 'ready' | 'unplugged' | 'tooOld';
  found: string | null;
  /** Bytes to download. */
  size: number;
  sharedWith: string[];
}

export type Step = { kind: 'download' | 'unpack'; name: string; done: number; size: number } | { kind: 'write' };

/** Why something did not work, as the program tells it. */
export type Trouble =
  | { kind: 'missing' | 'wrongFolder' | 'running' | 'cancelled' }
  | { kind: 'needs'; need: Need }
  | { kind: 'lacks'; files: string[] }
  | { kind: 'old' | 'refused'; name: string }
  | { kind: 'full'; folder: string; lacks: number }
  | { kind: 'forbidden'; folder: string }
  | { kind: 'damaged'; file: string }
  | { kind: 'foreign'; files: string[] }
  | { kind: 'offline'; name: string; reason: string }
  | { kind: 'changed'; name: string }
  | { kind: 'failed'; what: string; reason: string };

export interface Entry {
  file: string;
  id: string;
  name: string;
  authors: string[];
  toggles: Record<string, Toggle>;
  /** Differs after every change of the file. */
  stamp: string;
  error: string | null;
}

/** What the player changed about the body of an avatar. 1 is as the author made it. */
export interface Body {
  size: number;
  head: number;
  swing: number;
}

export interface Settings {
  avatar: string;
  height: 'own' | 'game';
  /** By avatar id. */
  bodies: Record<string, Partial<Body> | undefined>;
  volume: number;
  maxTexture: number;
  showOthers: boolean;
  /** Whether the mouth moves when the player speaks, in games that know nothing of voices. */
  microphone: boolean;
  online: boolean;
  /** Whether that goes only for players with the same code. */
  friendsOnly: boolean;
  code: string;
  /** Avatars that never leave this computer, by id. */
  private: Record<string, boolean | null | undefined>;
  /** Avatars of others that the player does not want to see, by hash. */
  hidden: Record<string, boolean | null | undefined>;
  /** The address of another avatar server than the usual one, or empty. */
  relay: string;
  toggles: Record<string, Record<string, boolean>>;
  games: Record<string, Options | undefined>;
}

export interface Choices {
  language: '' | 'en' | 'ru';
  theme: '' | 'light' | 'dark';
  /** Whether the program and the mods renew themselves. Null until the player was asked. */
  asksForUpdates: boolean | null;
}

export const showWindow = () => invoke<void>('show_window');
export const choices = () => invoke<Choices>('choices');
export const choose = ({ language, theme, asksForUpdates }: Choices) => invoke<void>('choose', { language, theme, asksForUpdates });
/** Puts a newer version from GitHub in the place of this program, if the player allows it. Answers with its number when that did not work. */
export const renew = () => invoke<string | null>('renew');
/** Starts the version that lies in the place of this one. */
export const restart = () => invoke<void>('restart');

/** What can change while the window is open. `program` means that a new version lies in the place of this one. */
export type Change = 'avatars' | 'settings' | 'program';

export function watch(tell: (change: Change) => void) {
  const changes = new Channel<Change>();
  changes.onmessage = tell;
  return invoke<void>('watch', { changes });
}

export const games = () => invoke<Game[]>('games');
export const picture = (id: string) => invoke<ArrayBuffer>('picture', { id });
export const cancel = () => invoke<void>('cancel');
export const remove = (id: string, withSettings: boolean) =>
  invoke<{ changed: string[]; sharedWith: string[] }>('remove', { id, withSettings });
export const nameFolder = (id: string) => invoke<boolean>('name_folder', { id });
export const allowWriting = (id: string, allow: boolean) => invoke<void>('allow_writing', { id, allow });
/** Opens a game's folder, the `avatars`, the `releases` or the page of a loader. */
export const open = (what: string) => invoke<void>('open', { what });

export function install(id: string, replace: boolean, tell: (step: Step) => void) {
  const steps = new Channel<Step>();
  steps.onmessage = tell;
  return invoke<void>('install', { id, consent: { replace }, steps });
}

export const avatars = () => invoke<Entry[]>('avatars');
export const icon = (file: string) => invoke<ArrayBuffer>('icon', { file });
export const readAvatar = async (file: string) => new Uint8Array(await invoke<ArrayBuffer>('read_avatar', { file }));
/** Keeps the avatar that `opening` has opened. */
export const addOpened = () => invoke<string>('add_opened');
export const saveAvatar = (file: string, bytes: Uint8Array) => invoke<void>('save_avatar', bytes, { headers: { file } });
export const deleteAvatar = (file: string) => invoke<void>('delete_avatar', { file });

/** Somebody else's avatar. `time` is when it came, in milliseconds since 1970. */
export interface Met {
  hash: string;
  name: string;
  authors: string[];
  hasIcon: boolean;
  time: number;
}

export const met = () => invoke<Met[]>('met');
export const metIcon = (hash: string) => invoke<ArrayBuffer>('met_icon', { hash });
export const report = (hash: string) => invoke<void>('report', { hash });
export const keepPrivate = (file: string, id: string, on: boolean) => invoke<Settings>('keep_private', { file, id, on });

export const settings = () => invoke<Settings>('settings');
export const changeSettings = (patch: object) => invoke<Settings>('change_settings', { patch });

/** Whom an avatar can replace in a game, and what a build there still needs. */
export interface Cast {
  characters: { id: string; name: string; russian?: string | null }[];
  /** Who is an avatar now, with which one it was if this program built it. */
  worn: Record<string, Worn | null>;
  /** Whom an update of the game changed since. */
  outdated: string[];
  /** Whose avatars are built and wait until the game is closed. */
  waiting: string[];
  /** Archives of Sona's that somebody put among other mods. */
  strays: { file: string; character: string | null; size: number }[];
  /** Whether {@link portrait} works. */
  hasPictures: boolean;
  /** What has to be downloaded before the first build. */
  programs: Pick<Loader, 'name' | 'version' | 'page' | 'size'>[];
  /** How to get Valve's compiler when it is missing. */
  help: string | null;
  /** Whether Steam brings it when {@link askSteam} asks. */
  isInSteam: boolean;
}

export const cast = (game: string) => invoke<Cast>('cast', { game });
export const askSteam = (game: string) => invoke<void>('ask_steam', { game });

/** Downloads the programs that builds still need, or only the small one that shows `pictures` and previews. */
export function equip(pictures: boolean, tell: (step: Step) => void) {
  const steps = new Channel<Step>();
  steps.onmessage = tell;
  return invoke<void>('equip', { pictures, steps });
}
export const stopEquipping = () => invoke<void>('stop_equipping');
/** Lets the player show where the programs are already. */
export const namePrograms = () => invoke<boolean>('name_programs');

/** Empty if the game has no picture of the hero. */
export const portrait = (character: string) => invoke<ArrayBuffer>('portrait', { character });

/** Where the bones of a hero rest: 16 numbers for each human bone. */
export const heroRest = async (character: string) => new Float32Array(await invoke<ArrayBuffer>('hero_rest', { character }));
/** Gives characters their own looks back. */
export const takeOut = (game: string, characters: string[]) => invoke<void>('take_out', { game, characters });
/** Shows all avatars in Deadlock or none of them. They stay built. */
export const showBuilds = (game: string, on: boolean) => invoke<void>('show_builds', { game, on });
/** Moves an archive of Sona's from among other mods to the recycle bin. */
export const deleteStray = (file: string) => invoke<void>('delete_stray', { file });

/** What the player decides about a build for Deadlock besides the clothes. */
export interface BuildOptions {
  head: number;
  swing: boolean;
  maxTexture: number;
}

/** An avatar in the place of a character, and the state that its file had. */
export type Worn = Pick<Entry, 'file' | 'name' | 'stamp'>;

/** What the player wants a character to be. */
export interface Wish extends Worn {
  toggles: string[];
  options: BuildOptions;
}

/** Builds an avatar in the place of a character. `tell` hears the number of each step as it begins. */
export function build(game: string, character: string, wish: Wish, tell: (step: number) => void) {
  const steps = new Channel<number>();
  steps.onmessage = tell;
  return invoke<void>('build', { game, character, wish, steps });
}

/** Puts everything that was built into the game. Answers with other mods for the same characters. */
export const installBuilds = (game: string) => invoke<Record<string, string[]>>('install_builds', { game });

export function convertPostal(tell: (avatar: { name: string; error: string | null }) => void) {
  const done = new Channel<{ name: string; error: string | null }>();
  done.onmessage = tell;
  return invoke<void>('convert_postal', { done });
}
