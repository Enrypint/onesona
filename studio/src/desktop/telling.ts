// How the window tells sizes, troubles and texts of games.
import type { Game, Text, Trouble } from './computer';
import { sentence } from '../avatar';
import { language, t } from '../words.svelte';
import { games } from './installing.svelte';

export const pick = (text: Text) => text[language.now];

/** Whether a game has the mod, in a few words. */
export function status(game: Game): string {
  const { state, onlyBuilds } = game;
  if (game.isRunning && games.renews(game)) return t('Updates when the game is closed');
  if (state === 'notFound') return t('Not found');
  if (onlyBuilds && state === 'without') return t('No mod needed');
  if (onlyBuilds) return state === 'broken' ? t('The avatars do not show') : game.isOff ? t('The avatars are off') : t('Avatars added');
  return { without: t('Mod not installed'), ready: t('Mod installed'), old: t('Update available'), broken: t('Mod needs repair') }[state];
}

export function megabytes(bytes: number): string {
  if (bytes >= 1e9) return t('{number} GB', { number: (bytes / 1e9).toLocaleString(language.now, { maximumFractionDigits: 1 }) });
  const number = Math.max(0.1, bytes / 1e6).toLocaleString(language.now, { maximumFractionDigits: bytes < 1e7 ? 1 : 0 });
  return t('{number} MB', { number });
}

/** What went wrong and what to do about it. */
export function explain(trouble: Trouble): string {
  switch (trouble.kind) {
    case 'missing':
      return t('The game was moved. Choose its folder.');
    case 'wrongFolder':
      return t('The game is not in this folder.');
    case 'lacks':
      return t('There is no {file} in this folder.', { file: trouble.files.join(', ') });
    case 'old':
      return t('This version of {name} is too old.', trouble);
    case 'refused':
      return t('The server refuses to hand out {name}. Try again later, or download it yourself and choose the folder.', trouble);
    case 'full':
      return t('Disk {disk} needs {size} more free space.', { disk: trouble.folder.split('\\')[0]!, size: megabytes(trouble.lacks) });
    case 'running':
      return t('Close the game and try again.');
    case 'forbidden':
      return t('No permission to write into {folder}.', trouble);
    case 'damaged':
      return t("The game's file {file} is damaged. Let Steam check the game's files.", trouble);
    case 'foreign':
      return t('Files of other mods are in the way: {files}', { files: trouble.files.join(', ') });
    case 'offline':
      return t('{name} did not download. Check the connection. ({reason})', trouble);
    case 'changed':
      return t('{name} has changed and was not used. Update Onesona.', trouble);
    case 'cancelled':
      return '';
    case 'failed':
      return [trouble.what, sentence(trouble.reason)].filter(Boolean).join(': ');
  }
}
