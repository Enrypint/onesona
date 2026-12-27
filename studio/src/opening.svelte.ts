// Models that come from outside: picked in a dialog or dropped on the window. The program opens them, whatever made them.
import { Channel, invoke } from '@tauri-apps/api/core';
import type { Trouble } from './desktop/computer';
import { unpack, type NewModel } from './document';
import type { Manifest } from './engine';
import { t } from './words.svelte';

/** A package, a project or a whole model in the files that the player gave us. */
export interface Bundle {
  path: string;
  name: string;
  kind: 'package' | 'project' | 'model' | 'blender';
  bytes: number | null;
  isOld: boolean;
  /** What most people came for. */
  isLikely: boolean;
}

export interface Model {
  path: string;
  name: string;
  short: string;
  isLight: boolean;
}

/** What the program answers when it was asked to open something. */
type Opened = { kind: 'ready'; missing: string[]; isBody: boolean } | { kind: 'several'; bundles: Bundle[]; models: Model[] } | { kind: 'noBlender' };

/** What the window shows over everything else meanwhile. */
type Shown = { kind: 'busy'; name: string } | { kind: 'noBody'; name: string } | Exclude<Opened, { kind: 'ready' }> | { kind: 'missing'; names: string[] } | { kind: 'failed'; trouble: Trouble };

type Drag = { kind: 'over'; x: number; y: number } | { kind: 'left' } | { kind: 'dropped'; x: number; y: number; paths: string[] };
type Take = (paths: string[], under: HTMLElement | null) => void;
/** The paths of a bundle, which can be empty, and of a model in it. */
type Chosen = { bundle: string; model: string };

export const modelsIn = (bundle: string) => invoke<Model[]>('models_in', { bundle });
export const modelPicture = (bundle: string, model: string) => invoke<ArrayBuffer>('model_picture', { bundle, model });

class Opening {
  shown = $state.raw<Shown>();
  /** What lies under the files that hang over the window. */
  under = $state.raw<HTMLElement | null>();
  #answer?: (answer?: Chosen | 'yes') => void;
  #take?: Take;

  /** Hands dropped files to `take` until the returned function is called. */
  listen(take: Take): () => void {
    this.#take = take;
    const drops = new Channel<Drag>();
    drops.onmessage = (drag) => {
      const under = drag.kind === 'left' ? undefined : (document.elementFromPoint(drag.x, drag.y) as HTMLElement | null);
      this.under = drag.kind === 'over' ? under : undefined;
      if (drag.kind === 'dropped' && !this.shown) this.#take?.(drag.paths, under ?? null);
    };
    invoke('watch_drops', { drops });
    return () => this.#take === take && (this.#take = undefined);
  }

  /** Lets the player pick files. Answers whether one is open now. */
  async pick(wantsBody = false): Promise<boolean> {
    const paths = await invoke<string[] | null>('pick_model', { title: t('Models and avatars') });
    return !!paths?.length && this.open(paths, wantsBody);
  }

  /** Opens files or a folder. Asks which package or model is meant when there are several, and tells what is wrong. */
  async open(paths: string[], wantsBody = false): Promise<boolean> {
    const name = paths[0]!.replace(/.*[\\/]/, '');
    try {
      this.shown = { kind: 'busy', name };
      let opened: Opened = await invoke('open_model', { paths });
      if (opened.kind === 'several') {
        const chosen = await this.#ask(opened);
        if (!chosen || chosen === 'yes') {
          invoke('close_offer');
          return false;
        }
        this.shown = { kind: 'busy', name };
        opened = await invoke<Opened>('take_model', { ...chosen });
      }
      if (opened.kind !== 'ready') {
        await this.#ask(opened);
        return false;
      }
      if (opened.missing.length) await this.#ask({ kind: 'missing', names: opened.missing });
      // Shops sell ears, clothes and pads for avatars in the same kind of file.
      if (wantsBody && !opened.isBody && !(await this.#ask({ kind: 'noBody', name }))) return false;
      this.shown = undefined;
      return true;
    } catch (trouble) {
      await this.#ask({ kind: 'failed', trouble: trouble as Trouble });
      return false;
    }
  }

  /** Lets the player pick a picture for a material. */
  async picture(): Promise<{ name: string; bytes: Uint8Array } | undefined> {
    const path = await invoke<string | null>('pick_picture', { title: t('Pictures') });
    if (!path) return;
    try {
      const bytes = new Uint8Array(await invoke<ArrayBuffer>('read_picture', { path }));
      const name = path.replace(/.*[\\/]/, '').replace(/\.\w+$/, '');
      return { name: name + (bytes[0] === 0x89 ? '.png' : '.jpg'), bytes };
    } catch (trouble) {
      await this.#ask({ kind: 'failed', trouble: trouble as Trouble });
    }
  }

  /** The model that is open now, for the editor. */
  async model(): Promise<NewModel> {
    const files = unpack(new Uint8Array(await invoke<ArrayBuffer>('read_opened')));
    const { name, model, bones } = JSON.parse(new TextDecoder().decode(files['sona.json'])) as Manifest;
    return { name: name + model.replace(/.*(?=\.)/, ''), bytes: files[model]!, bones };
  }

  #ask(shown: Shown): Promise<Chosen | 'yes' | undefined> {
    this.shown = shown;
    return new Promise((resolve) => (this.#answer = resolve));
  }

  /** Closes the window's question. */
  answer(answer?: Chosen | 'yes') {
    if (this.shown?.kind === 'busy') return;
    this.shown = undefined;
    this.#answer?.(answer);
  }
}

export const opening = new Opening();
