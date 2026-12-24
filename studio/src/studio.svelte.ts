// Everything the panels share: the document with its history, the selection and what the preview is doing.
import { Avatar, sentence, type Finding } from './avatar';
import { blank, changes, fromFiles, pack, seenBy, touches, unusedName, without, withoutOrphans } from './document';
import type { Doc, Files, Game, Kind } from './document';
import type { Look, Manifest, Model, Patch, Reaction, Trigger } from './engine';
import type { PoseName } from './poses';
import * as session from './session';
import { t } from './words.svelte';

export type View = 'full' | 'eyes' | 'arms';
export type Gizmo = 'translate' | 'rotate' | 'scale';
interface Selection {
  kind: Kind;
  name: string;
}
export interface Highlight {
  kind: 'part' | 'material' | 'shape' | 'bone';
  name: string;
}

const STEPS = 200;
const STATES: Trigger[] = ['dead', 'lowHealth', 'burning', 'sleeping'];
export const isState = (trigger: Trigger) => STATES.includes(trigger);

/** What the editor belongs to when it is part of a bigger program: where to go back to, and where to save. */
export interface Host {
  back: () => void;
  save: (avatar: Uint8Array) => Promise<void>;
}

export class Studio {
  host = $state.raw<Host>();
  /** While somebody looks through a library, avatars leave no history and are not kept in the browser. */
  browsing = false;
  readonly avatar = new Avatar();
  doc = $state.raw<Doc>();
  game = $state<Game | ''>('');
  manifest = $derived(this.doc && seenBy(this.doc, this.game));
  selected = $state.raw<Selection>();

  model = $state.raw<Model>();
  problems = $state.raw<Finding[]>([]);
  /** Counts opened avatars, so that the stage knows when to look at a new one. */
  opened = 0;
  /** Name of the file being read. */
  reading = $state('');
  failure = $state('');
  keptAt = $state.raw<Date>();
  saved = $state.raw<Doc>();

  pose = $state<PoseName>('stand');
  view = $state<View>('full');
  gizmo = $state<Gizmo>('translate');
  /** `light`, `dark`, or empty to follow the system. */
  theme = $state('');
  highlight = $state.raw<Highlight>();
  /** Which toggles the preview wears. */
  worn = $state.raw<Record<string, boolean>>({});
  /** States such as `burning` that the preview is in. */
  running = $state.raw<Trigger[]>([]);
  /** Reaction that the preview keeps wearing. */
  held = $state('');

  #past = $state.raw<Doc[]>([]);
  #future = $state.raw<Doc[]>([]);
  canUndo = $derived(this.#past.length > 0);
  canRedo = $derived(this.#future.length > 0);
  #gesture = '';
  #checking = 0;

  /** Opens files as a new avatar. The last one stays in the undo history. */
  async open(files: Files | Promise<Files>, name: string) {
    this.reading = name;
    this.failure = '';
    try {
      const [given] = await Promise.all([files, painted()]);
      const doc = fromFiles(given);
      this.avatar.clear();
      this.avatar.load(doc.files, doc.manifest);
      this.game = '';
      this.running = [];
      this.opened++;
      this.#replace(doc);
      if (this.browsing) this.#past = [];
      this.saved = doc;
    } catch (error) {
      if (this.doc) this.#refresh();
      this.#fail(t('{name} did not open.', { name }), error);
    }
    this.reading = '';
  }

  /** Continues where the last visit ended. */
  async resume() {
    const doc = await session.recall().catch(() => undefined);
    if (!doc || this.doc) return;
    this.reading = doc.manifest.name;
    await painted();
    this.doc = doc;
    this.#refresh();
    this.reading = '';
  }

  /** Changes the avatar, for the chosen game only if there is one. Edits of one `gesture` undo together. */
  edit(change: (manifest: Manifest, files: Files) => void, gesture = '') {
    if (!this.doc || !this.manifest) return;
    const [doc, manifest, files] = [this.doc, structuredClone(this.manifest), { ...this.doc.files }];
    change(manifest, files);
    const next = this.game ? { ...this.#patched(this.game, changes(doc.manifest, manifest)), files } : { ...doc, manifest, files };
    this.#replace(withoutOrphans(doc, next), gesture);
  }

  /** Adds a model that a bone carries and selects it. */
  addProp(file: string, bytes: Uint8Array) {
    const name = unusedName(file.replace(/\.\w+$/, ''), this.manifest!.props);
    this.edit((manifest, files) => {
      files[`props/${file}`] = bytes;
      manifest.props[name] = { ...blank('props'), model: `props/${file}`, bone: 'head' };
    });
    this.select('props', name);
  }

  /** Swaps the model, as after another export, and keeps everything set up around it. */
  replaceModel(file: string, bytes: Uint8Array) {
    const path = this.game ? `games/${this.game}/${file}` : file;
    this.edit((manifest, files) => {
      files[path] = bytes;
      manifest.model = path;
    });
  }

  /** Ends a gesture: the author let go of a control or left a field. */
  settle() {
    this.#gesture = '';
  }

  undo() {
    this.#step(this.#past, (doc, past) => ((this.#past = past), (this.#future = [...this.#future, doc])));
  }

  redo() {
    this.#step(this.#future, (doc, future) => ((this.#future = future), (this.#past = [...this.#past, doc])));
  }

  /** Edits and shows the avatar as one game sees it, with the toggles that are on there. */
  choose(game: Game | '') {
    if (game === this.game) return;
    this.game = game;
    this.avatar.clear();
    this.running = [];
    this.#refresh();
  }

  /** Whether the chosen game has its own value for the setting at `path`. */
  overrides(path: string[]) {
    return !!this.game && touches(this.doc?.games[this.game], path);
  }

  /** Makes the chosen game use the common value again. */
  reset(path: string[]) {
    if (this.doc && this.game) this.#replace(this.#patched(this.game, without(this.doc.games[this.game] ?? {}, path)));
  }

  select(kind: Kind, name: string) {
    this.selected = { kind, name };
    if (kind === 'toggles') this.wear(name, true);
    this.hold(kind === 'reactions' ? name : '');
  }

  deselect() {
    this.selected = undefined;
    this.hold('');
  }

  wear(toggle: string, on: boolean) {
    this.avatar.preview?.setToggle(Object.keys(this.manifest!.toggles).indexOf(toggle), on);
    this.#readToggles();
  }

  /** Reports to the engine what a game would report, and plays the sounds it answers with. */
  react({ on, tier }: Reaction) {
    const starts = !this.running.includes(on);
    if (isState(on)) this.running = starts ? [...this.running, on] : this.running.filter((state) => state !== on);
    const strength = isState(on) ? Number(starts) : tier === 'small' ? 0.1 : 1;
    this.avatar.preview?.trigger(on, strength).forEach((sound) => this.play(sound));
  }

  play(path: string) {
    const url = URL.createObjectURL(new Blob([this.doc!.files[path] as BlobPart]));
    const sound = new Audio(url);
    sound.onended = () => URL.revokeObjectURL(url);
    sound.play().catch((error) => this.#fail(t('{name} did not play.', { name: path }), error));
  }

  /** Keeps the look of a reaction on while it is being edited, or of none. */
  hold(reaction: string) {
    this.held = reaction;
    this.tryOn();
  }

  /** Wears what the author is working on over the toggles: the held reaction, the selected prop and `extra`. */
  tryOn(extra: Partial<Look> = {}) {
    const { show = [], hide = [], materials, shapes }: Partial<Look> = this.manifest?.reactions[this.held] ?? {};
    const prop = this.selected?.kind === 'props' ? [this.selected.name] : [];
    const look: Look = {
      show: [...show, ...prop],
      hide,
      materials: { ...materials, ...extra.materials },
      shapes: { ...shapes, ...extra.shapes },
    };
    this.avatar.preview?.hold(JSON.stringify(look));
  }

  /** Marks something in the viewport, or nothing. Shapes are also worn, to see what they do. */
  point(kind?: Highlight['kind'], name = '') {
    this.tryOn(kind === 'shape' ? { shapes: { [name]: 1 } } : {});
    this.highlight = kind && { kind, name };
  }

  pack() {
    return pack(this.doc!);
  }

  #patched(game: Game, patch: Patch): Doc {
    const { [game]: _, ...others } = this.doc!.games;
    const games = Object.keys(patch).length ? { ...this.doc!.games, [game]: patch } : others;
    return { ...this.doc!, games };
  }

  #replace(doc: Doc, gesture = '') {
    if (this.doc && (!gesture || gesture !== this.#gesture)) this.#past = [...this.#past, this.doc].slice(-STEPS);
    this.#future = [];
    this.#gesture = gesture;
    this.doc = doc;
    this.#refresh();
  }

  #step(from: Doc[], move: (current: Doc, rest: Doc[]) => void) {
    const next = from.at(-1);
    if (!next || !this.doc) return;
    move(this.doc, from.slice(0, -1));
    this.doc = next;
    this.#gesture = '';
    this.#refresh();
  }

  /** Shows the document in the preview, then checks and keeps it once the author pauses. */
  #refresh() {
    const [doc, manifest, selected] = [this.doc!, this.manifest!, this.selected];
    if (selected && !(selected.name in manifest[selected.kind])) this.selected = undefined;
    try {
      this.avatar.load(doc.files, manifest);
      this.model = this.avatar.model;
      this.#readToggles();
      this.hold(this.held in manifest.reactions ? this.held : '');
      this.failure = '';
    } catch (error) {
      this.#fail(t('The preview shows the last version that worked.'), error);
    }
    clearTimeout(this.#checking);
    this.#checking = setTimeout(() => {
      this.problems = this.avatar.check(doc);
      if (this.browsing || this.host) return;
      session.keep(doc).then(
        () => (this.keptAt = new Date()),
        (error) => this.#fail(t('This browser did not keep your work. Save the avatar to a file.'), error),
      );
    }, 300) as unknown as number;
  }

  #readToggles() {
    const on = this.avatar.preview?.toggles() ?? [];
    this.worn = Object.fromEntries(Object.keys(this.manifest?.toggles ?? {}).map((name, i) => [name, on[i] === 1]));
  }

  #fail(what: string, error: unknown) {
    const reason = error instanceof WebAssembly.RuntimeError ? t('The file is damaged or uses something Sona cannot read.') : (error as Error).message;
    this.failure = `${what} ${sentence(reason)}`;
  }
}

/** Resolves after the browser has drawn the current state. */
const painted = () => new Promise((done) => setTimeout(done, 40));

export const overrideCount = (doc: Doc | undefined, game: Game): number => {
  const leaves = (value: unknown): number =>
    value && typeof value === 'object' && !Array.isArray(value) ? Object.values(value).reduce((sum, v) => sum + leaves(v), 0) : 1;
  return doc?.games[game] ? leaves(doc.games[game]) : 0;
};

export const studio = new Studio();
