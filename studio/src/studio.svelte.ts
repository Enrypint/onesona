// Everything the panels share: the document with its history, the selection and what the preview is doing.
import { Avatar, sentence, type Finding } from './avatar';
import { blank, changes, compact, fromFiles, mention, pack, seenBy, switched, touches, unusedName, without, withoutOrphans } from './document';
import type { Change, Doc, Entry, Files, Game, Kind, NewModel } from './document';
import { mirrored } from './bones';
import { complete } from './engine';
import type { Chain, Look, Manifest, Model, Patch, Physics, Reaction, Trigger } from './engine';
import type { PoseName } from './poses';
import { t } from './words.svelte';

export type View = 'full' | 'eyes' | 'arms';
export type Gizmo = 'translate' | 'rotate' | 'scale';
interface Selection {
  kind: Kind;
  name: string;
}
export interface Highlight {
  /** A chain is named by its first bone. */
  kind: 'part' | 'material' | 'shape' | 'bone' | 'chain' | 'collider';
  name: string;
}

/** A choice of a bone. The stage shows the joints and takes a click on one as the answer. */
export interface Picking {
  /** What choosing a bone of the model answers, for those that can be chosen. */
  bones: (string | undefined)[];
  value?: string;
  pick: (bone: string) => void;
}

const STEPS = 200;
const STATES: Trigger[] = ['dead', 'lowHealth', 'burning', 'sleeping'];
export const isState = (trigger: Trigger) => STATES.includes(trigger);

/** Where the editor goes back to, and where it saves. */
export interface Host {
  back: () => void;
  save: (avatar: Uint8Array) => Promise<void>;
}

export class Studio {
  /** Is there while an avatar is edited. */
  host = $state.raw<Host>();
  readonly avatar = new Avatar();
  doc = $state.raw<Doc>();
  game = $state<Game | ''>('');
  manifest = $derived(this.doc && seenBy(this.doc, this.game));
  selected = $state.raw<Selection>();
  /** A new entry that still needs a name. */
  unnamed = $state.raw<Selection>();

  model = $state.raw<Model>();
  physics = $state.raw<Physics>({ springs: [], colliders: {} });
  problems = $state.raw<Finding[]>([]);
  /** Counts opened avatars, so that the stage knows when to look at a new one. */
  opened = 0;
  /** Name of the file being read. */
  reading = $state('');
  failure = $state('');
  saved = $state.raw<Doc>();

  pose = $state<PoseName>('stand');
  view = $state<View>('full');
  gizmo = $state<Gizmo>('translate');
  highlight = $state.raw<Highlight>();
  picking = $state.raw<Picking>();
  /** Shows the bones in the viewport. */
  bones = $state(false);
  /** Which toggles the preview wears. */
  worn = $state.raw<Record<string, boolean>>({});
  /** States such as `burning` that the preview is in. */
  running = $state.raw<Trigger[]>([]);
  /** Reaction that the preview keeps wearing. */
  held = $state('');
  /** Whose proportions the preview has, or empty for its own. */
  guise = $state('');
  /** What a player changes about the body: its size, that of its head, and how much ears and tails swing. */
  tuning = { size: 1, head: 1, swing: 1 };

  #past = $state.raw<Doc[]>([]);
  #future = $state.raw<Doc[]>([]);
  canUndo = $derived(this.#past.length > 0);
  canRedo = $derived(this.#future.length > 0);
  #gesture = '';
  #checking = 0;

  /** Opens files as a new avatar with a history of its own. */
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
      this.#past = [];
      this.saved = doc;
    } catch (error) {
      if (this.doc) this.#refresh();
      this.#fail(t('{name} did not open.', { name }), error);
    }
    this.reading = '';
  }

  /** Saves the edited avatar. Answers whether it worked. */
  async save(): Promise<boolean> {
    const { doc } = this;
    if (!doc || !this.host) return false;
    try {
      await this.host.save(pack(doc));
      this.saved = doc;
    } catch (error) {
      const reason = (error as { reason?: string }).reason ?? '';
      this.#fail(t('The avatar was not saved.'), new Error(reason));
    }
    return this.saved === doc;
  }

  /** Changes the avatar, for the chosen game only if there is one. Edits of one `gesture` undo together. */
  edit(change: (manifest: Manifest, files: Files) => void, gesture = '') {
    if (!this.doc || !this.manifest) return;
    const [doc, manifest, files] = [this.doc, structuredClone(this.manifest), { ...this.doc.files }];
    change(manifest, files);
    const next = this.game ? { ...this.#patched(this.game, changes(doc.manifest, manifest)), files } : { ...doc, manifest, files };
    this.#replace(withoutOrphans(doc, next), gesture);
  }

  /** Changes something about a part or a material. What is as in the model is not written down. */
  adjust<K extends Change>(kind: K, name: string, change: Partial<Entry<K>>, gesture = '') {
    this.edit((manifest) => {
      const entries = manifest[kind] as Record<string, Entry<K>>;
      entries[name] = { ...blank(kind), ...entries[name], ...change };
      if (!Object.keys(compact(kind, entries[name])).length) delete entries[name];
    }, gesture && `${kind} ${name} ${gesture}`);
  }

  /** Whether a part is there right now. As in the engine, the last look that names it decides. */
  isShown(part: string, isOptional: boolean): boolean {
    const { toggles, reactions } = this.manifest!;
    const looks: Look[] = Object.keys(toggles).flatMap((name) => (this.worn[name] ? toggles[name]! : []));
    const held = reactions[this.held];
    const last = (held ? [...looks, held] : looks).findLast(({ show, hide }) => show.includes(part) || hide.includes(part));
    return last ? !last.hide.includes(part) : !isOptional;
  }

  /** Shows or hides a part. If looks decide about it, they are switched. Without any, it is for good. */
  setShown(part: string, shown: boolean) {
    const { toggles, reactions } = this.manifest!;
    const against = shown ? 'hide' : 'show';
    const wrong = Object.keys(toggles).filter((name) => this.worn[name] && toggles[name]![against].includes(part));
    for (const name of wrong) this.wear(name, false);
    if (this.held && reactions[this.held]![against].includes(part)) return this.hold('');
    if (shown) {
      const shows = (looks: Record<string, Look>) => Object.keys(looks).filter((name) => looks[name]!.show.includes(part));
      const [toggle, ...others] = shows(toggles);
      if (toggle) return [toggle, ...others].some((name) => this.worn[name]) || this.wear(toggle, true);
      const [reaction] = shows(reactions);
      if (reaction) return this.hold(reaction);
    }
    if (!wrong.length) this.adjust('parts', part, { hidden: !shown });
  }

  /** Puts a picture on a material. */
  addTexture(material: string, { name, bytes }: { name: string; bytes: Uint8Array }) {
    const [, plain, end] = /^(.*?)(\.\w+)?$/.exec(`textures/${name}`)!;
    const taken = Object.fromEntries(Object.keys(this.doc!.files).map((path) => [path.replace(/\.\w+$/, ''), true]));
    const path = unusedName(plain!, taken) + (end ?? '');
    this.edit((manifest, files) => {
      files[path] = bytes;
      manifest.materials[material] = { ...blank('materials'), ...manifest.materials[material], texture: path };
    });
  }

  /** Makes a second material that looks the same, for toggles to use, and returns its name. */
  copyMaterial(material: string): string {
    const known = Object.fromEntries(this.model!.materials.map(({ name }) => [name, true]));
    const name = unusedName(material, { ...known, ...this.manifest!.materials });
    this.edit((manifest) => {
      const own = manifest.materials[material] ?? blank('materials');
      manifest.materials[name] = { ...own, copy: own.copy ?? material };
    });
    return name;
  }

  /** Takes a material that was made here away, and out of all looks. */
  removeMaterial(material: string) {
    this.edit((manifest) => {
      delete manifest.materials[material];
      for (const look of [...Object.values(manifest.toggles), ...Object.values(manifest.reactions)]) {
        look.materials = Object.fromEntries(Object.entries(look.materials).filter((swap) => !swap.includes(material)));
      }
    });
  }

  /** Adds a model that a bone carries and selects it. */
  addProp({ name: file, bytes }: NewModel) {
    const name = unusedName(file.replace(/\.\w+$/, ''), this.manifest!.props);
    this.edit((manifest, files) => {
      files[`props/${file}`] = bytes;
      manifest.props[name] = { ...blank('props'), model: `props/${file}`, bone: 'head' };
    });
    this.select('props', name);
  }

  /** Swaps the model, as after another export, and keeps everything set up around it. */
  replaceModel({ name, bytes, bones }: NewModel) {
    const path = this.game ? `games/${this.game}/${name}` : name;
    this.edit((manifest, files) => {
      files[path] = bytes;
      manifest.model = path;
      // What the new file knows about its bones is right for it. Without that, the author's choice stays.
      if (bones && Object.keys(bones).length) manifest.bones = bones;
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

  /** Adds an empty entry to a list and selects it. */
  add<K extends Kind>(kind: K, name = '', entry: Partial<Entry<K>> = {}) {
    const free = unusedName(name || t('New'), this.manifest![kind]);
    this.edit((manifest) => void ((manifest[kind] as Record<string, unknown>)[free] = { ...blank(kind), ...entry }));
    this.select(kind, free);
    if (!name) this.unnamed = { kind, name: free };
  }

  /** To the engine, props are bones as well, and so are the nodes that hold a mesh next to its skeleton. */
  isBone = (bone: Model['bones'][number]) => !(bone.name in this.manifest!.props) && (bone.moves || !this.#partNames.has(bone.name));
  #partNames = $derived(new Set(this.model?.parts.map((part) => part.name)));

  remove(kind: Kind, name: string) {
    this.edit((manifest) => {
      delete manifest[kind][name];
      mention(manifest, kind, name);
    });
  }

  /** The bone that a chain begins with, by the name that the model has for it. */
  rootOf = (chain: Chain) => this.model?.bones[chain.joints[0]!.bone]?.name ?? '';

  /** Makes a chain of the model an entry that can be changed, together with the one on the other side of the body. */
  adopt(chain: Chain) {
    const root = this.rootOf(chain);
    const isTwin = (other: Chain) => other !== chain && other.name === null && this.rootOf(other) === mirrored(root);
    const name = unusedName(root, this.manifest!.springs);
    this.edit((manifest) => {
      for (const one of [chain, ...this.physics.springs.filter(isTwin)]) {
        // The engine writes its numbers without a long tail.
        const { springs } = complete({ springs: { own: one.settings } });
        manifest.springs[unusedName(this.rootOf(one), manifest.springs)] = springs.own!;
      }
    });
    this.select('springs', name);
  }

  /** Shows the settings of the chain that a bone swings with, or where to begin with one of the model. */
  chooseChain(bone: number) {
    const chain = this.physics.springs.find((chain) => chain.joints.some((joint) => joint.bone === bone));
    if (!chain) return;
    if (chain.name !== null) return this.select('springs', chain.name);
    const row = document.querySelector(`[data-chain="${CSS.escape(this.rootOf(chain))}"]`);
    row?.closest('details')?.setAttribute('open', '');
    row?.scrollIntoView({ block: 'center' });
    row?.animate([{ background: 'var(--accent)' }, {}], 700);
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
    const { toggles } = this.manifest!;
    for (const [name, is] of Object.entries(switched(toggles, toggle, on))) this.avatar.preview?.setToggle(Object.keys(toggles).indexOf(name), is);
    this.#readToggles();
  }

  /** Shows the avatar with the proportions of somebody else, or with its own. */
  stand(other?: { rest: Float32Array; name: string }) {
    if (this.avatar.rest === other?.rest) return;
    this.avatar.rest = other?.rest;
    this.guise = other?.name ?? '';
    if (!this.doc) return;
    const { worn } = this;
    this.avatar.clear();
    this.opened++;
    this.avatar.version++;
    this.#refresh();
    for (const [name, on] of Object.entries(worn)) this.wear(name, on);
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
    const { show = [], hide = [], materials, shapes, group = '' }: Partial<Look> = this.manifest?.reactions[this.held] ?? {};
    const prop = this.selected?.kind === 'props' ? [this.selected.name] : [];
    const look: Look = {
      show: [...show, ...prop],
      hide,
      materials: { ...materials, ...extra.materials },
      shapes: { ...this.#movedBy(group), ...shapes, ...extra.shapes },
      group,
    };
    this.avatar.preview?.hold(JSON.stringify(look));
  }

  /** The shapes that looks of a group move, all put back. */
  #movedBy(group: string): Look['shapes'] {
    const { toggles = {}, reactions = {} } = this.manifest ?? {};
    const looks: Look[] = [...Object.values(toggles), ...Object.values(reactions)].filter((look) => group && look.group === group);
    return Object.fromEntries(looks.flatMap(({ shapes }) => Object.keys(shapes).map((shape) => [shape, 0])));
  }

  /** Marks something in the viewport, or nothing. Shapes are also worn, to see what they do. */
  point(kind?: Highlight['kind'], name = '') {
    this.tryOn(kind === 'shape' ? { shapes: { [name]: 1 } } : {});
    this.highlight = kind && { kind, name };
  }

  /** Says which bone of the model a human bone is. Empty means that the model has none. */
  nameBone(human: string, bone: string) {
    this.edit(({ bones }) => {
      // A bone stands for one human bone only.
      for (const other of Object.keys(bones)) if (bone && bones[other] === bone) delete bones[other];
      bones[human] = bone;
    });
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

  /** Shows the document in the preview, then checks it once the author pauses. */
  #refresh() {
    const [doc, manifest, selected] = [this.doc!, this.manifest!, this.selected];
    if (selected && !(selected.name in manifest[selected.kind])) this.selected = undefined;
    try {
      this.avatar.load(doc.files, manifest);
      this.model = this.avatar.model;
      this.physics = this.avatar.physics;
      this.#readToggles();
      this.hold(this.held in manifest.reactions ? this.held : '');
      this.failure = '';
    } catch (error) {
      this.#fail(t('The preview shows the last version that worked.'), error);
    }
    clearTimeout(this.#checking);
    this.#checking = setTimeout(() => (this.problems = this.avatar.check(doc)), 300) as unknown as number;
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
