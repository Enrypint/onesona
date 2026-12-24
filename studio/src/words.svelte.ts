// The words of the studio and of the desktop program. The code has the English ones, `russian.ts` the others.
import { russian } from './russian';

export type Words = keyof typeof russian;

class Language {
  /** `en`, `ru`, or empty for the language of the browser. */
  chosen = $state<'' | 'en' | 'ru'>('');
  now = $derived(this.chosen || (navigator.language.startsWith('ru') ? 'ru' : 'en'));
}
export const language = new Language();

const plurals = new Intl.PluralRules('ru');

/** The words in the player's language. Names in braces are filled in from `values`. Russian has three forms of a word for
    numbers: `{count|игра|игры|игр}` becomes the one that fits. */
export function t(words: Words, values: Record<string, string | number> = {}): string {
  const text = language.now === 'ru' ? russian[words] : words;
  return text.replace(/\{(\w+)(?:\|([^|}]*)\|([^|}]*)\|([^|}]*))?\}/g, (_, name, one, few, many) => {
    if (one === undefined) return String(values[name]);
    const form = plurals.select(Number(values[name]));
    return form === 'one' ? one : form === 'few' ? few : many;
  });
}

/** Translates a sentence of the engine, which speaks English, by the pattern that it fits. */
export function translated(sentence: string): string {
  if (language.now === 'en') return sentence;
  for (const words of Object.keys(russian) as Words[]) {
    const names: string[] = [];
    const plain = words.replace(/[.*+?^$()|[\]\\]/g, '\\$&');
    const pattern = plain.replace(/\{(\w+)\}/g, (_, name) => (names.push(name), '(.+?)'));
    const found = new RegExp(`^${pattern}$`).exec(sentence);
    if (found) {
      const values = found.slice(1).map((value) => (Object.hasOwn(russian, value) ? russian[value as Words] : value));
      return t(words, Object.fromEntries(names.map((name, i) => [name, values[i]!])));
    }
  }
  return sentence;
}
