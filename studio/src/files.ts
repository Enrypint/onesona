// Reads files and folders that the author picks or drops, and saves packages.
import { unpack, type Files } from './document';

/** Hidden files and built packages are not part of an avatar's folder. */
const belongs = (path: string) => !/(^|\/)\.|\.sona$/i.test(path);

export function pick(accept: string, folder = false): Promise<File[]> {
  return new Promise((resolve) => {
    const input = document.createElement('input');
    Object.assign(input, { type: 'file', accept, multiple: folder, webkitdirectory: folder, hidden: true });
    input.onchange = () => (resolve([...input.files!]), input.remove());
    input.oncancel = () => (resolve([]), input.remove());
    document.body.append(input);
    input.click();
  });
}

/** Turns picked files into an avatar's files. A package is unpacked, a folder loses its own name. */
export async function gather(files: File[]): Promise<Files> {
  const [first] = files;
  if (first && files.length === 1 && /\.sona$/i.test(first.name)) return unpack(await first.bytes());
  const entries = files.map(async (file) => [file.webkitRelativePath.replace(/^[^/]*\//, '') || file.name, await file.bytes()] as const);
  return Object.fromEntries((await Promise.all(entries)).filter(([path]) => belongs(path)));
}

export const nameOf = ([first]: File[]) => first?.webkitRelativePath.split('/')[0] || first?.name || '';

/** Reads what was dropped on the page: files or a folder. */
export async function dropped(data: DataTransfer): Promise<Files> {
  const files = [...data.files];
  const folder = [...data.items].map((item) => item.webkitGetAsEntry()).find((entry) => entry?.isDirectory);
  if (!folder) return gather(files);
  const found: Files = {};
  await walk(folder as FileSystemDirectoryEntry, '', found);
  return found;
}

const fileOf = (entry: FileSystemFileEntry) => new Promise<File>((resolve, reject) => entry.file(resolve, reject));

async function walk(folder: FileSystemDirectoryEntry, prefix: string, files: Files) {
  const reader = folder.createReader();
  // The reader hands out at most 100 entries at a time.
  for (let batch; (batch = await new Promise<FileSystemEntry[]>((done, fail) => reader.readEntries(done, fail))).length; ) {
    for (const entry of batch.filter((entry) => belongs(entry.name))) {
      if (entry.isDirectory) await walk(entry as FileSystemDirectoryEntry, `${prefix}${entry.name}/`, files);
      else files[prefix + entry.name] = await (await fileOf(entry as FileSystemFileEntry)).bytes();
    }
  }
}

/** Where the last save went, so that the next one needs no questions. */
let target: { name: string; handle: FileSystemFileHandle } | undefined;

/** Makes the next save ask for a place, because another avatar is open now. */
export const forgetTarget = () => void (target = undefined);

/** Writes a file and tells whether the author went through with it. */
export async function save(name: string, content: Uint8Array): Promise<boolean> {
  if ('showSaveFilePicker' in window) {
    try {
      if (target?.name !== name) target = { name, handle: await (window.showSaveFilePicker as SavePicker)({ suggestedName: name }) };
      const writer = await target.handle.createWritable();
      await writer.write(content as BufferSource);
      await writer.close();
      return true;
    } catch (error) {
      if ((error as Error).name === 'AbortError') return false;
      target = undefined;
    }
  }
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([content as BlobPart]));
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
  return true;
}

type SavePicker = (options: { suggestedName: string }) => Promise<FileSystemFileHandle>;
