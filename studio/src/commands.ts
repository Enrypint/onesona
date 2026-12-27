// The actions behind buttons, keyboard shortcuts and dropped files.
import { opening } from './opening.svelte';
import { studio } from './studio.svelte';

export type DropTarget = 'model' | 'prop';

/** Takes in a model that was dropped on the editor. */
export async function drop(paths: string[], target: DropTarget) {
  if (!(await opening.open(paths))) return;
  const model = await opening.model();
  if (target === 'model') studio.replaceModel(model);
  else studio.addProp(model);
}

/** Tries the selected toggle or reaction. */
export function trySelected() {
  const { selected, manifest } = studio;
  if (selected?.kind === 'toggles') studio.wear(selected.name, !studio.worn[selected.name]);
  if (selected?.kind === 'reactions') studio.react(manifest!.reactions[selected.name]!);
}

export function deleteSelected() {
  const { selected } = studio;
  if (selected) studio.remove(selected.kind, selected.name);
}
