// How the window tells sizes, troubles and texts of games.
import type { Text, Trouble } from './computer';
import { sentence } from '../avatar';
import { language, t } from '../words.svelte';

export const pick = (text: Text) => text[language.now];

export function megabytes(bytes: number): string {
  const number = Math.max(0.1, bytes / 1e6).toLocaleString(language.now, { maximumFractionDigits: bytes < 1e7 ? 1 : 0 });
  return t('{number} MB', { number });
}

/** What went wrong and what to do about it. */
export function explain(trouble: Trouble): string {
  switch (trouble.kind) {
    case 'missing':
      return t('The game is not where it was. Choose its folder.');
    case 'wrongFolder':
      return t('The game is not in this folder. Choose the one with its program file.');
    case 'running':
      return t('The game is running or still closing. Close it and try again.');
    case 'forbidden':
      return t('Windows does not let you write into {folder}.', trouble);
    case 'foreign':
      return t('Files that Sona did not put there are in the way: {files}', { files: trouble.files.join(', ') });
    case 'offline':
      return t('{name} could not be downloaded. Check the internet connection. ({reason})', trouble);
    case 'changed':
      return t('{name} is not the file that Sona knows, so it was thrown away. Look for a newer Onesona.', trouble);
    case 'cancelled':
      return '';
    case 'failed':
      return [trouble.what, sentence(trouble.reason)].filter(Boolean).join(': ');
  }
}
