// The actions behind buttons, keyboard shortcuts and dropped files.
import type { Files } from './document';
import { dropped, forgetTarget, gather, nameOf, pick, save } from './files';
import { studio } from './studio.svelte';

export async function open(files: Promise<Files>, name: string) {
  forgetTarget();
  await studio.open(files, name);
}

async function choose(folder: boolean) {
  const files = await pick('.vrm,.glb,.sona', folder);
  if (files.length) await open(gather(files), nameOf(files));
}
export const openFile = () => choose(false);
export const openFolder = () => choose(true);

export type DropTarget = 'avatar' | 'model' | 'prop';

export async function drop(data: DataTransfer, target: DropTarget) {
  const name = data.files[0]?.name ?? '';
  const files = dropped(data);
  if (!studio.doc || target === 'avatar' || !/\.(vrm|glb)$/i.test(name)) return open(files, name);
  const model = (await files)[name]!;
  if (target === 'model') studio.replaceModel(name, model);
  else studio.addProp(name, model);
}

export async function saveAvatar() {
  const { doc } = studio;
  if (!doc) return;
  if (studio.host) {
    await studio.host.save(studio.pack());
    studio.saved = doc;
    return;
  }
  const name = (doc.manifest.name || 'avatar').replace(/[\\/:*?"<>|]/g, '');
  if (await save(`${name}.sona`, studio.pack())) studio.saved = doc;
}

/** Tries the selected toggle or reaction. */
export function trySelected() {
  const { selected, manifest } = studio;
  if (selected?.kind === 'toggles') studio.wear(selected.name, !studio.worn[selected.name]);
  if (selected?.kind === 'reactions') studio.react(manifest!.reactions[selected.name]!);
}

export function deleteSelected() {
  const { selected } = studio;
  if (selected) studio.edit((manifest) => void delete manifest[selected.kind][selected.name]);
}
