// Avatars that are being built for games with formats of their own. Builds go on while the player looks at another page.
import { language, translated } from '../words.svelte';
import * as computer from './computer';
import type { Entry, Step, Trouble, Wish } from './computer';
import { games } from './installing.svelte';
import { library } from './library.svelte';

export interface Character {
  id: string;
  /** In the player's language, and in English when that is another word. */
  name: string;
  english: string;
}

interface Job {
  character: string;
  wish: Wish;
}

/** How often to see whether the game was closed. */
const PATIENCE = 5000;

class Building {
  readonly game: string;
  cast = $state.raw<computer.Cast>();
  /** The characters that the player has chosen on the page. */
  chosen = $state.raw<string[]>([]);
  /** The file of the avatar that they become. Nothing before the player chooses one. */
  #file = $state('');
  /** Addresses of the game's own pictures, by character. */
  faces = $state.raw<Record<string, string>>({});

  /** How far the programs for builds are on their way. */
  arriving = $state.raw<Step>();
  /** Builds, one after the other. The first one runs now. */
  queue = $state.raw<Job[]>([]);
  /** How many the queue has done. */
  done = $state(0);
  /** The number of the step that runs now. */
  step = $state(0);
  /** Other mods for characters that are avatars since a moment ago. */
  rivals = $state.raw<Record<string, string[]>>({});
  /** Why a build did not work, by character. */
  failures = $state.raw<Record<string, Trouble>>({});
  trouble = $state.raw<Trouble>();
  #asking?: ReturnType<typeof setTimeout>;
  #showing = Promise.resolve();

  characters = $derived.by((): Character[] => {
    const all = (this.cast?.characters ?? []).map(({ id, name, russian }) => {
      const shown = language.now === 'ru' ? (russian ?? translated(name)) : name;
      return { id, name: shown, english: shown === name ? '' : name };
    });
    return all.sort((a, b) => a.name.localeCompare(b.name));
  });
  /** Whether something is missing for a build. */
  isBlocked = $derived(!!this.cast && (this.cast.programs.length > 0 || !!this.cast.help));

  entry = $derived(this.#avatar(this.#file) ?? library.worn ?? library.list?.find(({ error }) => !error));

  /** Characters whose avatar or own model is another one since the build. */
  outdated = $derived(
    Object.entries(this.cast?.worn ?? {}).flatMap(([id, wish]) => {
      const entry = this.#avatar(wish?.file);
      const isOld = entry && (entry.stamp !== wish?.stamp || this.cast!.outdated.includes(id));
      return isOld && !this.isQueued(id) && !this.cast!.waiting.includes(id) ? [id] : [];
    }),
  );

  constructor(game: string) {
    this.game = game;
    const character = localStorage.getItem(`character/${game}`);
    if (character) this.chosen = [character];
  }

  #avatar(file?: string): Entry | undefined {
    return library.list?.find((entry) => entry.file === file && !entry.error);
  }

  /** The avatar as it is dressed on its own page, for one of the characters. */
  #job(character: string, entry: Entry): Job {
    const { file, name, stamp } = entry;
    const { head, swing } = library.body(entry);
    const toggles = Object.entries(library.toggles(entry)).flatMap(([name, on]) => (on ? [name] : []));
    const options = { head, swing: swing > 0, maxTexture: library.settings?.maxTexture ?? 2048 };
    return { character, wish: { file, name, stamp, toggles, options } };
  }

  called(id: string) {
    return this.characters.find((character) => character.id === id)?.name ?? id;
  }

  isQueued(id: string) {
    return this.queue.some(({ character }) => character === id);
  }

  async look() {
    await computer.cast(this.game).then((cast) => (this.cast = cast), (trouble) => (this.trouble = trouble));
  }

  /** Gets the picture of a character. The first one takes a while, because all come out of the game at once. */
  async face(character: string) {
    if (!this.cast?.hasPictures || character in this.faces) return;
    this.faces = { ...this.faces, [character]: '' };
    try {
      const bytes = await computer.portrait(character);
      if (bytes.byteLength) this.faces = { ...this.faces, [character]: URL.createObjectURL(new Blob([bytes])) };
    } catch {
      // The next look at the page tries again. A name is enough to choose somebody.
      const { [character]: _, ...others } = this.faces;
      this.faces = others;
    }
  }

  async namePrograms() {
    this.trouble = undefined;
    await computer.namePrograms().catch((trouble) => (this.trouble = trouble));
    await this.look();
  }

  async askSteam() {
    this.trouble = undefined;
    await computer.askSteam(this.game).catch((trouble) => (this.trouble = trouble));
  }

  /** Downloads what is missing for builds, or only what `pictures` need. */
  async equip(pictures = false) {
    this.trouble = undefined;
    this.arriving = { kind: 'write' };
    try {
      await computer.equip(pictures, (step) => this.arriving && (this.arriving = step));
    } catch (error) {
      const trouble = error as Trouble;
      if (trouble.kind !== 'cancelled') this.trouble = trouble;
    }
    await this.look();
    this.arriving = undefined;
  }

  /** Chooses one character, with the avatar that it is now. */
  choose(character: string) {
    this.chosen = [character];
    localStorage.setItem(`character/${this.game}`, character);
    this.#file = this.#avatar(this.cast?.worn[character]?.file)?.file ?? this.#file;
  }

  /** Chooses one more character, or one less. */
  include(character: string) {
    const isIn = this.chosen.includes(character);
    this.chosen = isIn ? this.chosen.filter((other) => other !== character) : [...this.chosen, character];
  }

  /** Chooses the avatar for them. */
  dress(file: string) {
    this.#file = file;
  }

  /** Shows the avatar as it will be built. Whoever tries several quickly sees only the last one. */
  preview(entry: Entry) {
    this.#showing = this.#showing.then(async () => {
      if (this.entry !== entry) return;
      await library.show(entry);
      // It becomes as tall as the hero.
      library.tune({ ...library.body(entry), size: 1 });
    });
  }

  /** Builds the avatar for everybody who is chosen. */
  add() {
    const { entry } = this;
    if (entry) this.#enqueue(this.chosen.map((character) => this.#job(character, entry)));
  }

  /** Builds again what is outdated. */
  renew() {
    this.#enqueue(this.outdated.map((character) => this.#job(character, this.#avatar(this.cast!.worn[character]!.file)!)));
  }

  #enqueue(jobs: Job[]) {
    const [now, ...later] = this.queue;
    const isAgain = (id: string) => jobs.some(({ character }) => character === id);
    const without = <T>(list: Record<string, T>) => Object.fromEntries(Object.entries(list).filter(([id]) => !isAgain(id)));
    [this.failures, this.rivals, this.trouble] = [without(this.failures), without(this.rivals), undefined];
    this.queue = [...(now ? [now] : []), ...later.filter(({ character }) => !isAgain(character)), ...jobs];
    if (!now && jobs.length) this.#work();
  }

  async #work() {
    [this.done, this.step] = [0, 0];
    if (this.isBlocked) await this.equip();
    if (this.isBlocked) this.queue = [];
    for (let job; (job = this.queue[0]); this.queue = this.queue.slice(1)) {
      const { character, wish } = job;
      this.step = 0;
      try {
        await computer.build(this.game, character, wish, (step) => (this.step = step));
        await this.#install();
      } catch (trouble) {
        this.failures = { ...this.failures, [character]: trouble as Trouble };
      }
      this.done++;
    }
  }

  /** Keeps only the build that runs. */
  cancel() {
    this.queue = this.queue.slice(0, 1);
  }

  /** Puts what is built into the game, now or as soon as the game is closed. */
  async settle() {
    await this.look();
    // Who was chosen the last time shows what it wears.
    if (!this.#file && this.chosen.length === 1) this.choose(this.chosen[0]!);
    if (this.cast?.waiting.length && !this.queue.length) await this.#install();
  }

  async #install() {
    clearTimeout(this.#asking);
    try {
      this.rivals = { ...this.rivals, ...(await computer.installBuilds(this.game)) };
    } catch (error) {
      const trouble = error as Trouble;
      if (trouble.kind === 'running') this.#asking = setTimeout(() => this.settle(), PATIENCE);
      else this.trouble = trouble;
    }
    games.look();
    await this.look();
  }

  /** Gives the chosen characters their own looks back. */
  async takeOut() {
    await this.#change(() => computer.takeOut(this.game, this.chosen.filter((id) => id in (this.cast?.worn ?? {}))));
  }

  /** Shows the avatars in the game or not. They stay built. */
  async show(on: boolean) {
    await this.#change(() => computer.showBuilds(this.game, on));
  }

  async deleteStray(file: string) {
    await this.#change(() => computer.deleteStray(file));
  }

  async #change(act: () => Promise<void>) {
    this.trouble = undefined;
    await act().catch((trouble) => (this.trouble = trouble));
    games.look();
    await this.look();
  }
}

const buildings = new Map<string, Building>();

export function building(game: string) {
  // What is derived in it would otherwise end with the page that asks first, and the next one would show an empty list.
  if (!buildings.has(game)) $effect.root(() => void buildings.set(game, new Building(game)));
  return buildings.get(game)!;
}

/** POSTAL 2 takes all avatars at once. */
class Converting {
  running = $state(false);
  done = $state.raw<{ name: string; error: string | null }[]>([]);
  trouble = $state.raw<Trouble>();

  async start() {
    [this.running, this.done, this.trouble] = [true, [], undefined];
    await computer.convertPostal((avatar) => (this.done = [...this.done, avatar])).catch((trouble) => (this.trouble = trouble));
    this.running = false;
  }
}

export const converting = new Converting();

/** Whether something is being built or downloaded for a build. */
export const isBuilding = () => converting.running || [...buildings.values()].some(({ queue, arriving }) => queue.length > 0 || !!arriving);
