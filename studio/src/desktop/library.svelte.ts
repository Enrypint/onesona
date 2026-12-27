// The avatars on this computer and the one that the player wears in every game.
import { switched, unpack, type Kind } from '../document';
import { studio } from '../studio.svelte';
import * as computer from './computer';
import type { Body, Entry, Settings, Trouble } from './computer';

/** The body as its author made it. */
export const OWN_BODY: Body = { size: 1, head: 1, swing: 1 };

class Library {
  list = $state.raw<Entry[]>();
  settings = $state.raw<Settings>();
  /** The file of the avatar in the middle, which is the worn one unless it is broken. */
  shown = $state('');
  trouble = $state.raw<Trouble>();
  /** Which state of the shown file the middle has. */
  #stamp = '';
  #isElsewhere = false;

  entry = $derived(this.list?.find((entry) => entry.file === this.shown));
  worn = $derived(this.list?.find((entry) => entry.id === this.settings?.avatar && !entry.error));

  /** `isElsewhere` says that the page of a game decides which avatar is in the middle. */
  async look(isElsewhere = false) {
    this.#isElsewhere = isElsewhere;
    await this.#take(await computer.avatars(), await computer.settings());
  }

  /** Takes over what a game or somebody else has changed. The editor looks again when it closes. */
  async follow(change: 'avatars' | 'settings') {
    if (!this.list || !this.settings || studio.host) return;
    const list = change === 'avatars' ? await computer.avatars() : this.list;
    const settings = change === 'settings' ? await computer.settings() : this.settings;
    if (JSON.stringify([list, settings]) !== JSON.stringify([this.list, this.settings])) await this.#take(list, settings);
  }

  async #take(list: Entry[], settings: Settings) {
    [this.list, this.settings] = [list, settings];
    if (this.#isElsewhere) return;
    if (this.worn) await this.show(this.worn);
    else if (!this.entry?.error) this.shown = '';
  }

  async show(entry: Entry) {
    this.trouble = undefined;
    const isOpen = this.shown === entry.file && this.#stamp === entry.stamp && studio.doc;
    [this.shown, this.#stamp] = [entry.file, entry.stamp];
    if (entry.error) return;
    if (!isOpen) await studio.open(computer.readAvatar(entry.file).then(unpack), entry.name);
    for (const [name, on] of Object.entries(this.toggles(entry))) studio.wear(name, on);
    this.tune(this.body(entry));
  }

  /** Wears an avatar in every game, or none. */
  async choose(entry?: Entry) {
    if (entry) await this.show(entry);
    else this.shown = '';
    if (!entry?.error) await this.#change({ avatar: entry?.id ?? '' });
  }

  body({ id }: Entry): Body {
    return { ...OWN_BODY, ...this.settings?.bodies[id] };
  }

  /** Shows a body without saving it. */
  tune(body: Body) {
    studio.tuning = body;
  }

  async reshape(entry: Entry, body: Partial<Body>) {
    await this.#change({ bodies: { [entry.id]: body } });
    this.tune(this.body(entry));
  }

  /** What is on when a game shows this avatar: the player's own choice, or the author's. */
  toggles({ id, toggles }: Entry): Record<string, boolean> {
    const chosen = this.settings?.toggles[id] ?? {};
    return Object.fromEntries(Object.entries(toggles).map(([name, toggle]) => [name, chosen[name] ?? toggle.on]));
  }

  async toggle({ id, toggles }: Entry, name: string, on: boolean) {
    studio.wear(name, on);
    await this.#change({ toggles: { [id]: switched(toggles, name, on) } });
  }

  isPrivate({ id }: Entry): boolean {
    return this.settings?.private[id] ?? false;
  }

  /** Keeps an avatar on this computer, or lets others see it again. */
  async keepPrivate({ file, id }: Entry, on: boolean) {
    await this.#try(async () => void (this.settings = await computer.keepPrivate(file, id, on)));
  }

  /** Keeps the avatar that was opened, and wears it. */
  async add() {
    await this.#try(async () => {
      const file = await computer.addOpened();
      this.list = await computer.avatars();
      const added = this.list.find((entry) => entry.file === file);
      this.shown = '';
      if (added) await this.choose(added);
    });
  }

  async delete(entry: Entry) {
    await this.#try(() => computer.deleteAvatar(entry.file));
    this.shown = '';
    await this.look();
  }

  /** Hands the shown avatar to the editor and takes it back changed. `add` begins with a new entry of this kind. */
  edit(entry: Entry, add?: Kind) {
    studio.stand();
    this.tune(OWN_BODY);
    studio.host = {
      back: () => {
        studio.host = undefined;
        // What was not saved goes.
        this.shown = '';
        this.look();
      },
      save: (avatar) => computer.saveAvatar(entry.file, avatar),
    };
    if (add) studio.add(add);
  }

  async #change(patch: object) {
    await this.#try(async () => void (this.settings = await computer.changeSettings(patch)));
  }

  async #try(act: () => Promise<void>) {
    this.trouble = undefined;
    await act().catch((error) => {
      // Files that the page itself could not read come as plain errors.
      this.trouble = error instanceof Error ? { kind: 'failed', what: '', reason: error.message } : error;
    });
  }
}

export const library = new Library();
