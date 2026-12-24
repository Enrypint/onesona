// The sample avatars, as they are in the repository. Their files are loaded when somebody chooses one.
import type { Files } from './document';

const urls = import.meta.glob<string>('../../avatars/*/**/*', { query: '?url', import: 'default', eager: true });

/** Rusk comes first, because he suits most games. */
export const samples = [
  { name: 'Rusk', folder: '../../avatars/rusk/' },
  { name: 'Pip', folder: '../../avatars/pip/' },
];

export async function readSample(folder: string): Promise<Files> {
  const files = Object.entries(urls).filter(([path]) => path.startsWith(folder));
  const read = files.map(async ([path, url]) => [path.slice(folder.length), await (await fetch(url)).bytes()] as const);
  return Object.fromEntries(await Promise.all(read));
}
