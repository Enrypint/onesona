// Keeps the open avatar in this browser, so that closing the tab loses nothing.
import type { Doc } from './document';

function store(mode: IDBTransactionMode): Promise<IDBObjectStore> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open('sona-studio', 1);
    request.onupgradeneeded = () => request.result.createObjectStore('session');
    request.onerror = () => reject(request.error);
    request.onsuccess = () => resolve(request.result.transaction('session', mode).objectStore('session'));
  });
}

const settled = <T>(request: IDBRequest<T>) =>
  new Promise<T>((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });

export const keep = async (doc: Doc) => settled((await store('readwrite')).put(doc, 'doc'));
export const recall = async (): Promise<Doc | undefined> => settled((await store('readonly')).get('doc'));
