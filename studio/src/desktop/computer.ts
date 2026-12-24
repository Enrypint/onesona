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
  /** Nothing has to be installed. An avatar that was built for the game is all there is. */
  onlyBuilds: boolean;
  open: Text;
  note: Text | null;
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

export type Step = { kind: 'download'; name: string; done: number; size: number } | { kind: 'write' };

/** Why something did not work, as the program tells it. */
export type Trouble =
  | { kind: 'missing' | 'wrongFolder' | 'running' | 'cancelled' }
  | { kind: 'forbidden'; folder: string }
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
  hasIcon: boolean;
  error: string | null;
}

export interface Settings {
  avatar: string;
  height: 'own' | 'game';
  volume: number;
  maxTexture: number;
  showOthers: boolean;
  relay: string;
  toggles: Record<string, Record<string, boolean>>;
}

export interface Choices {
  language: '' | 'en' | 'ru';
  theme: '' | 'light' | 'dark';
  asksForUpdates: boolean | null;
}

export const showWindow = () => invoke<void>('show_window');
export const choices = () => invoke<Choices>('choices');
export const choose = ({ language, theme, asksForUpdates }: Choices) => invoke<void>('choose', { language, theme, asksForUpdates });
export const newest = () => invoke<string | null>('newest');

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
export const addAvatar = (bytes: Uint8Array) => invoke<string>('add_avatar', bytes);
export const saveAvatar = (file: string, bytes: Uint8Array) => invoke<void>('save_avatar', bytes, { headers: { file } });
export const deleteAvatar = (file: string) => invoke<void>('delete_avatar', { file });

export const settings = () => invoke<Settings>('settings');
export const changeSettings = (patch: object) => invoke<Settings>('change_settings', { patch });

/** Whom an avatar can replace in a game, and what a build there still needs. */
export interface Cast {
  characters: { id: string; name: string; russian?: string | null }[];
  tools: ('viewer' | 'csdk')[];
  help: string | null;
}

/** Another mod for the same character, and whether it wins over ours, if that is known. */
export type Rival = [file: string, wins: boolean | null];

export const cast = (game: string) => invoke<Cast>('cast', { game });
export const nameTool = (tool: 'viewer' | 'csdk') => invoke<boolean>('name_tool', { tool });
export const portrait = (hero: string) => invoke<ArrayBuffer>('portrait', { hero });

/** Builds an avatar in the place of a character and installs it. `tell` hears the number of each step as it begins. */
export function build(game: string, file: string, character: string, toggles: string[], tell: (step: number) => void) {
  const steps = new Channel<number>();
  steps.onmessage = tell;
  return invoke<{ rivals: Rival[] }>('build', { game, file, character, toggles, steps });
}

/** Installs an avatar that was built while the game was running. */
export const installBuild = (game: string, character: string) => invoke<{ rivals: Rival[] }>('install_build', { game, character });

export function convertPostal(tell: (avatar: { name: string; error: string | null }) => void) {
  const done = new Channel<{ name: string; error: string | null }>();
  done.onmessage = tell;
  return invoke<void>('convert_postal', { done });
}
