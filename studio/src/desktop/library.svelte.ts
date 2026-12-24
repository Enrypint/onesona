// The avatars on this computer, the one that is shown, and what the player wears in every game.
import { fromFiles, pack, unpack, type Files } from '../document';
import { studio } from '../studio.svelte';
import * as computer from './computer';
import type { Entry, Settings, Trouble } from './computer';

class Library {
  list = $state.raw<Entry[]>();
  settings = $state.raw<Settings>();
  /** The file of the avatar in the middle. */
  shown = $state('');
  trouble = $state.raw<Trouble>();

  entry = $derived(this.list?.find((entry) => entry.file === this.shown));
  worn = $derived(this.list?.find((entry) => entry.id === this.settings?.avatar && !entry.error));

  async look() {
    [this.list, this.settings] = await Promise.all([computer.avatars(), computer.settings()]);
    if (!this.entry) {
      const first = this.worn ?? this.list.find((entry) => !entry.error);
      if (first) await this.show(first);
    }
  }

  async show(entry: Entry) {
    this.shown = entry.file;
    this.trouble = undefined;
    if (entry.error) return;
    await studio.open(computer.readAvatar(entry.file).then(unpack), entry.name);
    for (const [name, on] of Object.entries(this.toggles(entry))) studio.wear(name, on);
  }

  /** What is on when a game shows this avatar: the player's own choice, or the author's. */
  toggles({ id, toggles }: Entry): Record<string, boolean> {
    const chosen = this.settings?.toggles[id] ?? {};
    return Object.fromEntries(Object.entries(toggles).map(([name, toggle]) => [name, chosen[name] ?? toggle.on]));
  }

  async toggle({ id }: Entry, name: string, on: boolean) {
    studio.wear(name, on);
    await this.#change({ toggles: { [id]: { [name]: on } } });
  }

  /** Wears an avatar in every game. An empty id means the games' own characters. */
  async wear(id: string) {
    await this.#change({ avatar: id });
  }

  /** Takes in a package, or makes one of a model. */
  async add(files: Promise<Files>) {
    await this.#try(async () => {
      const file = await computer.addAvatar(pack(fromFiles(await files)));
      this.list = await computer.avatars();
      const added = this.list.find((entry) => entry.file === file);
      if (added) await this.show(added);
    });
  }

  async delete(entry: Entry) {
    await this.#try(() => computer.deleteAvatar(entry.file));
    this.shown = '';
    await this.look();
  }

  /** Hands the shown avatar to the editor and takes it back changed. */
  edit(entry: Entry) {
    studio.browsing = false;
    studio.host = {
      back: () => {
        studio.host = undefined;
        studio.browsing = true;
        this.look().then(() => this.entry && this.show(this.entry));
      },
      save: (avatar) => computer.saveAvatar(entry.file, avatar),
    };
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
