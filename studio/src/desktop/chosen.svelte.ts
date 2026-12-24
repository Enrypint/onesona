// What the player decided about this program: its language, its look, and whether it asks for new versions.
import * as computer from './computer';
import type { Choices } from './computer';
import { language as words } from '../words.svelte';

class Chosen implements Choices {
  language = $state<Choices['language']>('');
  theme = $state<Choices['theme']>('');
  asksForUpdates = $state<boolean | null>(null);

  async load() {
    this.#take(await computer.choices());
  }

  async change(patch: Partial<Choices>) {
    this.#take({ language: this.language, theme: this.theme, asksForUpdates: this.asksForUpdates, ...patch });
    await computer.choose(this);
  }

  #take({ language, theme, asksForUpdates }: Choices) {
    Object.assign(this, { language, theme, asksForUpdates });
    words.chosen = language;
    document.documentElement.style.colorScheme = theme || 'light dark';
  }
}

export const chosen = new Chosen();
