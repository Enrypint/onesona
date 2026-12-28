// The games on this computer and the work on them, one at a time.
import * as computer from './computer';
import type { Game, Loader, Step, Trouble } from './computer';
import { chosen } from './chosen.svelte';

/** Two games can need different versions of one loader. */
export const title = (loader: Pick<Loader, 'name' | 'version'>) => `${loader.name} ${loader.version}`;

const WAITING = ['without', 'old', 'broken'];

class Games {
  list = $state.raw<Game[]>();
  /** Games that are being worked on or wait for their turn. The first one is worked on now. */
  queue = $state.raw<string[]>([]);
  step = $state.raw<Step>();
  /** The game whose page is open. */
  shown = $state('');
  troubles = $state.raw<Record<string, Trouble>>({});

  found = $derived((this.list ?? []).filter((game) => game.state !== 'notFound'));
  absent = $derived((this.list ?? []).filter((game) => game.state === 'notFound'));
  /** Games that have Sona, in whatever state. */
  having = $derived(this.found.filter((game) => game.state !== 'without'));
  /** Games where one press is enough. The others say what they need first. */
  waiting = $derived(
    this.found.filter(
      (game) => WAITING.includes(game.state) && !game.need && !game.onlyBuilds && game.isWritable && !game.isRunning && !game.tooOld && !game.foreign.length,
    ),
  );

  /** Mods that did not renew themselves. The player sees why and can press the button. */
  #stuck = new Set<string>();

  async look() {
    if (!this.queue.length) this.list = await computer.games();
  }

  /** Whether the mod of a game renews itself as soon as the game is closed. Nothing is downloaded without a question. */
  renews(game: Game): boolean {
    const isFree = game.isWritable && !game.tooOld && !game.foreign.length && !this.downloads([game]).length;
    // An update of the game makes it forget the avatars that were built for it.
    const isBehind = game.state === 'old' || (game.onlyBuilds && game.state === 'broken');
    return isBehind && isFree && chosen.asksForUpdates !== false && !this.#stuck.has(game.id);
  }

  /** Renews the mods that this program has in a newer version. */
  async renew() {
    await this.look();
    const games = this.found.filter((game) => !game.isRunning && this.renews(game));
    if (this.queue.length || !games.length) return;
    await this.install(games);
    // A game that is just closing still holds its files.
    this.troubles = Object.fromEntries(Object.entries(this.troubles).filter(([, trouble]) => trouble.kind !== 'running'));
    Object.keys(this.troubles).forEach((id) => this.#stuck.add(id));
  }

  /** The loaders that these games still need, each of them once. */
  downloads(games: Game[]): Loader[] {
    const needed = games.flatMap((game) => game.loaders).filter((loader) => loader.size > 0);
    return [...new Map(needed.map((loader) => [title(loader), loader])).values()];
  }

  async install(games: Game[], replace = false) {
    await this.#work(games, (id) => computer.install(id, replace, (step) => (this.step = step)));
  }

  /** Asks Windows for the right to write into the game's folder, and goes on with the installation. */
  async allow(game: Game) {
    await this.#work([game], (id) => computer.allowWriting(id, true));
    if (!this.troubles[game.id] && !game.onlyBuilds) await this.install([{ ...game, isWritable: true }]);
  }

  /** Gives up the right that {@link allow} asked for. */
  async forbid(game: Game) {
    await this.#work([game], (id) => computer.allowWriting(id, false));
  }

  async remove(game: Game, withSettings: boolean) {
    let left = { changed: [] as string[], sharedWith: [] as string[] };
    await this.#work([game], async (id) => (left = await computer.remove(id, withSettings)));
    return left;
  }

  async chooseFolder(game: Game) {
    await this.#work([game], (id) => computer.nameFolder(id));
  }

  cancel() {
    this.queue = this.queue.slice(0, 1);
    computer.cancel();
  }

  async #work(games: Game[], act: (id: string) => Promise<unknown>) {
    if (this.queue.length) return;
    this.queue = games.map((game) => game.id);
    this.troubles = {};
    for (let id; (id = this.queue[0]); this.queue = this.queue.slice(1)) {
      this.step = undefined;
      await act(id).catch((trouble: Trouble) => (this.troubles = { ...this.troubles, [id!]: trouble }));
      this.list = await computer.games();
    }
  }
}

export const games = new Games();
