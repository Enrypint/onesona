// Avatars that are being built for games with formats of their own. A build goes on while the player looks at another page.
import * as computer from './computer';
import type { Entry, Rival, Trouble } from './computer';

interface Built {
  avatar: string;
  character: string;
}

/** The builds for one game where an avatar takes the place of a character. */
class Building {
  cast = $state.raw<computer.Cast>();
  character = $state('');

  /** The number of the step that runs now. */
  step = $state<number>();
  installed = $state.raw<Built & { rivals: Rival[] }>();
  /** Built, but the game is running and has to be closed before the avatar can go into it. */
  waiting = $state.raw<Built>();
  trouble = $state.raw<Trouble>();

  constructor(readonly game: string) {
    this.character = localStorage.getItem(`character/${game}`) ?? '';
  }

  /** Whether something is missing for a build. */
  isBlocked = $derived(!!this.cast && (this.cast.tools.length > 0 || !!this.cast.help));

  async look() {
    await computer.cast(this.game).then((cast) => (this.cast = cast), (trouble) => (this.trouble = trouble));
  }

  async nameTool(tool: 'viewer' | 'csdk') {
    this.trouble = undefined;
    await computer.nameTool(tool).catch((trouble) => (this.trouble = trouble));
    await this.look();
  }

  choose(character: string) {
    [this.character, this.waiting] = [character, undefined];
    localStorage.setItem(`character/${this.game}`, character);
  }

  async build(entry: Entry, toggles: string[]) {
    this.step = 0;
    const { character } = this;
    const work = computer.build(this.game, entry.file, character, toggles, (step) => (this.step = step));
    await this.#put({ avatar: entry.name, character }, work);
    this.step = undefined;
  }

  /** Tries again to install what was built. */
  async install() {
    const built = this.waiting!;
    await this.#put(built, computer.installBuild(this.game, built.character));
  }

  async #put(built: Built, work: ReturnType<typeof computer.installBuild>) {
    [this.installed, this.waiting, this.trouble] = [undefined, undefined, undefined];
    try {
      this.installed = { ...built, ...(await work) };
    } catch (error) {
      const trouble = error as Trouble;
      if (trouble.kind === 'running') this.waiting = built;
      else this.trouble = trouble;
    }
  }
}

const all = new Map<string, Building>();

export function building(game: string): Building {
  if (!all.has(game)) all.set(game, new Building(game));
  return all.get(game)!;
}

/** The conversion of all avatars for POSTAL 2. */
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
