// Keeps the window, the mods and the program itself as new as what is on the disk.
import { studio } from '../studio.svelte';
import type { Words } from '../words.svelte';
import { building, isBuilding } from './building.svelte';
import * as computer from './computer';
import { games } from './installing.svelte';
import { library } from './library.svelte';

/** Keeps the page for the next version. */
const KEPT = 'page';
/** How long nobody may have touched the window before it closes and opens again. */
const CALM = 2000;
/** How often to see whether a game was closed. */
const PATIENCE = 10_000;

class Renewal {
  place = $state<Words>();
  /** The program closes in a moment and opens again. */
  isLeaving = $state(false);
  /** The program has just started itself again. */
  isDone = $state(false);
  /** A version that the player has to download. */
  newer = $state<string | null>(null);
  #isWaiting = false;
  #touched = 0;

  /** Goes on where the last version was, or looks for the page that helps most. */
  async start() {
    const kept = localStorage.getItem(KEPT);
    if (kept) {
      localStorage.removeItem(KEPT);
      [this.place, games.shown] = JSON.parse(kept);
      this.isDone = true;
      setTimeout(() => (this.isDone = false), 3 * CALM);
    }
    await Promise.all([games.look(), library.look()]);
    // Whoever has no mod yet needs one first.
    this.place ??= games.having.length ? 'Avatars' : 'Games';

    computer.watch((change) => (change === 'program' ? (this.#isWaiting = true) : library.follow(change)));
    setInterval(() => this.#isWaiting && this.#restart(), CALM / 2);
    setInterval(() => games.list?.some((game) => games.renews(game)) && games.renew(), PATIENCE);
    await games.renew();
    // An avatar may have waited for the end of a game when this program was closed.
    games.found.filter(({ onlyBuilds }) => onlyBuilds).forEach(({ id }) => building(id).settle());
  }

  /** Asks GitHub for a newer version of the program, which then starts by itself. */
  async ask() {
    this.newer = await computer.renew();
  }

  touch() {
    this.#touched = Date.now();
  }

  async #restart() {
    if (studio.host || games.queue.length || isBuilding() || Date.now() - this.#touched < CALM) return;
    [this.#isWaiting, this.isLeaving] = [false, true];
    // Time to read why the window goes.
    await new Promise((done) => setTimeout(done, CALM));
    localStorage.setItem(KEPT, JSON.stringify([this.place, games.shown]));
    // A file that does not start is no new version.
    await computer.restart().catch(() => {
      localStorage.removeItem(KEPT);
      this.isLeaving = false;
    });
  }
}

export const renewal = new Renewal();
