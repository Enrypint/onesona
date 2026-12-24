// The games on this computer and the work on them, one at a time.
import * as computer from './computer';
import type { Game, Loader, Step, Trouble } from './computer';

/** Two games can need different versions of one loader. */
export const title = (loader: Loader) => `${loader.name} ${loader.version}`;

const WAITING = ['without', 'old', 'broken'];

class Games {
  list = $state.raw<Game[]>();
  /** Games that are being worked on or wait for their turn. The first one is worked on now. */
  queue = $state.raw<string[]>([]);
  step = $state.raw<Step>();
  troubles = $state.raw<Record<string, Trouble>>({});

  found = $derived((this.list ?? []).filter((game) => game.state !== 'notFound'));
  absent = $derived((this.list ?? []).filter((game) => game.state === 'notFound'));
  /** Games that have Sona, in whatever state. */
  having = $derived(this.found.filter((game) => game.state !== 'without'));
  /** Games where one press is enough. The others say what they need first. */
  waiting = $derived(
    this.found.filter(
      (game) => WAITING.includes(game.state) && !game.onlyBuilds && game.isWritable && !game.isRunning && !game.tooOld && !game.foreign.length,
    ),
  );

  async look() {
    if (!this.queue.length) this.list = await computer.games();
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
