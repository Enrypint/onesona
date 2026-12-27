import { readFileSync } from 'node:fs';
import { beforeAll, expect, test } from 'vitest';
import { init } from '../src/engine';
import type { Studio } from '../src/studio.svelte';
import { tinyModel } from './model';

let document: typeof import('../src/document');
let studio: Studio;

beforeAll(async () => {
  await init({ module_or_path: readFileSync('build/engine/sona_wasm_bg.wasm') });
  document = await import('../src/document');
  // The language of this computer does not matter.
  (await import('../src/words.svelte')).language.chosen = 'en';
  studio = new (await import('../src/studio.svelte')).Studio();
  await studio.open(filesOf('robin'), 'robin');
  expect(studio.failure).toBe('');
}, 60_000);

/** The files of an avatar as the program makes them of a lone model. */
function filesOf(name: string) {
  const manifest = { id: `local.${name}`, name, version: '1.0.0', model: `${name}.glb` };
  return { 'sona.json': new TextEncoder().encode(JSON.stringify(manifest)), [`${name}.glb`]: tinyModel() };
}

/** Adds a prop and a toggle for it. */
function dressUp() {
  studio.addProp({ name: 'hat.glb', bytes: tinyModel('Brim') });
  studio.edit((manifest) => void (manifest.toggles.Hat = { ...document.blank('toggles'), show: ['hat'] }));
}

test('a saved avatar opens as the same avatar', () => {
  dressUp();
  studio.choose('minecraft');
  studio.edit((manifest) => void (manifest.props.hat!.position = [0, 0.3, 0]));
  studio.edit((manifest) => void delete manifest.toggles.Hat);
  studio.choose('');
  const doc = studio.doc!;
  const opened = document.fromFiles(document.unpack(document.pack(doc)));
  expect(opened).toEqual(doc);
  expect(document.seenBy(opened, 'minecraft').toggles).toEqual({});

  const written = JSON.parse(new TextDecoder().decode(document.toFiles(doc)['sona.json']));
  expect(written.toggles).toEqual({ Hat: { show: ['hat'] } });
  expect(written.id).toBe('local.robin');
});

test('edits for one game stay out of the others', () => {
  studio.choose('postal2');
  studio.edit((manifest) => void (manifest.name = 'Robin 2'));
  studio.edit((manifest) => void (manifest.toggles.Coat = { ...document.blank('toggles'), hide: ['Body'] }));
  expect(studio.doc!.games.postal2).toEqual({ name: 'Robin 2', toggles: { Coat: { hide: ['Body'] } } });
  expect(studio.doc!.manifest.name).toBe('robin');
  expect(studio.overrides(['name'])).toBe(true);
  expect(studio.overrides(['version'])).toBe(false);

  studio.reset(['toggles', 'Coat']);
  expect(studio.doc!.games.postal2).toEqual({ name: 'Robin 2' });
  studio.reset(['name']);
  expect(studio.doc!.games.postal2).toBeUndefined();
  studio.choose('');
});

test('one gesture is one step back', () => {
  const start = studio.doc;
  for (const name of ['R', 'Ro', 'Rob']) studio.edit((manifest) => void (manifest.name = name), 'name');
  studio.settle();
  studio.edit((manifest) => void (manifest.name = 'Robin'), 'name');
  studio.undo();
  expect(studio.manifest!.name).toBe('Rob');
  studio.undo();
  expect(studio.doc).toBe(start);
  studio.redo();
  studio.redo();
  expect(studio.manifest!.name).toBe('Robin');
  expect(studio.canRedo).toBe(false);
});

test('files leave with the last thing that uses them and return with undo', () => {
  studio.addProp({ name: 'cape.glb', bytes: tinyModel('Cloth') });
  studio.edit((manifest) => void delete manifest.props.cape);
  expect(studio.doc!.files).not.toHaveProperty('props/cape.glb');
  studio.undo();
  expect(studio.doc!.files).toHaveProperty('props/cape.glb');
  expect(studio.model!.parts.map((part) => part.name)).toContain('cape');
});

test('another avatar starts anew, and a bad file changes nothing', async () => {
  const before = studio.doc;
  await studio.open({ 'notes.txt': new Uint8Array(4) }, 'notes.txt');
  expect(studio.failure).toContain('notes.txt did not open');
  expect(studio.doc).toBe(before);
  await studio.open(filesOf('wren'), 'wren');
  expect(studio.manifest!.name).toBe('wren');
  expect(studio.canUndo).toBe(false);
});

test('saving tells whether it worked', async () => {
  const kept: Uint8Array[] = [];
  studio.host = { back: () => {}, save: async (avatar) => void kept.push(avatar) };
  studio.edit((manifest) => void (manifest.name = 'Wren 2'));
  expect(studio.saved).not.toBe(studio.doc);
  expect(await studio.save()).toBe(true);
  expect(studio.saved).toBe(studio.doc);
  expect(document.fromFiles(document.unpack(kept[0]!)).manifest.name).toBe('Wren 2');

  studio.host = { back: () => {}, save: () => Promise.reject({ kind: 'failed', what: '', reason: 'the disk is full' }) };
  studio.edit((manifest) => void (manifest.name = 'Wren 3'));
  expect(await studio.save()).toBe(false);
  expect(studio.failure).toContain('The disk is full');
  studio.host = undefined;
});

test('takes the proportions of a hero and keeps the clothes', () => {
  studio.edit((manifest) => void (manifest.toggles.Tail = { ...document.blank('toggles'), hide: ['Body'] }));
  studio.wear('Tail', true);
  const rest = new Float32Array(55 * 16).fill(NaN);
  studio.stand({ rest, name: 'Haze' });
  expect([studio.guise, studio.worn.Tail]).toEqual(['Haze', true]);
  studio.stand();
  expect([studio.guise, studio.worn.Tail]).toEqual(['', true]);
});

test('problems name their place', () => {
  studio.edit((manifest) => void (manifest.toggles.Lost = { ...document.blank('toggles'), show: ['Cape'] }));
  const problems = studio.avatar.check(studio.doc!);
  const lost = problems.find((problem) => problem.at.includes('Lost'));
  expect(lost).toMatchObject({ at: ['toggles', 'Lost', 'show', 'Cape'], fatal: true });
  expect(problems.map((problem) => problem.at.join('.'))).toContain('model.bones.leftHand');
});

test('authors say which bone is which', () => {
  const human = () => studio.model!.bones.map((bone) => bone.human);
  const missing = () => studio.avatar.check(studio.doc!).map((problem) => problem.at.join('.'));
  expect(human()).toContain('head');
  studio.nameBone('leftHand', 'Head');
  expect(human()).toContain('leftHand');
  expect(human()).not.toContain('head');
  expect(missing()).not.toContain('model.bones.leftHand');
  studio.nameBone('head', 'Head');
  expect(studio.manifest!.bones).toEqual({ head: 'Head' });
  expect(human()).toContain('head');
  studio.nameBone('head', '');
  expect(human()).not.toContain('head');
  expect(studio.avatar.check(studio.doc!).find((problem) => problem.at[2] === 'leftHand')!.message).toContain('as left hand, so');
  for (let i = 0; i < 3; i++) studio.undo();
  expect(human()).toContain('head');
});

test('bones have names for people', async () => {
  const { boneName } = await import('../src/bones');
  const { humanBones } = await import('../src/engine');
  const { language } = await import('../src/words.svelte');
  expect(boneName('leftHand')).toBe('left hand');
  expect(boneName('Tail.001')).toBe('Tail.001');
  language.chosen = 'ru';
  expect(boneName('leftHand')).toBe('левая кисть');
  expect(boneName('rightThumbProximal')).toBe('правый большой палец 2');
  const names = humanBones().map(boneName);
  expect(names.filter((name) => /[a-z]|undefined/i.test(name))).toEqual([]);
  expect(new Set(names).size).toBe(names.length);
  language.chosen = 'en';
});

test('a tail of the model can be changed, and a collider leaves with its mentions', async () => {
  await studio.open(filesOf('wren'), 'wren');
  studio.add('springs', 'Head', { bone: 'Body' });
  const [chain] = studio.physics.springs;
  expect(chain).toMatchObject({ name: 'Head', settings: null });
  expect(chain!.joints.some(({ tail }) => tail.some((axis) => axis !== 0))).toBe(true);
  studio.chooseChain(chain!.joints[0]!.bone);
  expect(studio.selected).toEqual({ kind: 'springs', name: 'Head' });

  studio.add('colliders', 'Hand', { bone: 'head', radius: 0.05 });
  studio.edit((manifest) => {
    Object.assign(manifest.springs.Head!, { stiffness: [0.2, 0.1], colliders: ['Hand'], limit: { shape: 'window', angle: 30, side: 20, rotation: [0, 0, 0] } });
  });
  expect(studio.failure).toBe('');
  expect(studio.physics.springs[0]!.colliders).toHaveLength(1);
  expect(studio.physics.springs[0]!.joints[0]!.reach).not.toBeNull();
  expect(studio.physics.colliders.Hand!.radius).toBeCloseTo(0.05);
  studio.remove('colliders', 'Hand');
  expect(studio.manifest!.springs.Head!.colliders).toEqual([]);

  const written = JSON.parse(new TextDecoder().decode(document.toFiles(studio.doc!)['sona.json']));
  expect(written.springs.Head).toEqual({ bone: 'Body', stiffness: [0.2, 0.1], limit: { shape: 'window', angle: 30, side: 20, rotation: [0, 0, 0] } });
});

test('one toggle of a group is on', async () => {
  await studio.open(filesOf('wren'), 'wren');
  const toggle = (group: string) => ({ ...document.blank('toggles'), group });
  studio.edit((manifest) => void (manifest.toggles = { Coat: toggle(''), Smile: toggle('Face'), Cry: toggle('Face') }));
  for (const name of ['Coat', 'Smile', 'Cry']) studio.wear(name, true);
  expect(studio.worn).toEqual({ Coat: true, Smile: false, Cry: true });
  studio.wear('Cry', false);
  expect(studio.worn).toEqual({ Coat: true, Smile: false, Cry: false });
});

test('names tell which bones are a pair', async () => {
  const { mirrored } = await import('../src/bones');
  const names = ['L.dog_ear', 'Hair_side_R', 'EarL.001', 'leftEar1', 'Right wrist', 'Tail', 'Lower_twist.L'];
  expect(names.map(mirrored)).toEqual(['R.dog_ear', 'Hair_side_L', 'EarR.001', 'rightEar1', 'Left wrist', 'Tail', 'Lower_twist.R']);
});

/** `sona.json` as it would be saved now. */
const written = () => JSON.parse(new TextDecoder().decode(document.toFiles(studio.doc!)['sona.json']));

test('parts and materials change, and only what differs is written', async () => {
  await studio.open(filesOf('robin'), 'robin');
  const [part, material] = [studio.model!.parts[0]!.name, studio.model!.materials[0]!.name];

  studio.adjust('parts', part, { hidden: true });
  expect(studio.model!.parts[0]!.optional).toBe(true);
  // Pulling at a colour is one step.
  for (const color of ['#200000', '#400000', '#800000']) studio.adjust('materials', material, { color }, 'color');
  studio.adjust('materials', material, { transparency: 'blend', opacity: 0.5 });
  expect(studio.model!.materials[0]).toMatchObject({ color: [128 / 255, 0, 0, 0.5].map((value) => expect.closeTo(value, 5)), blend: true });
  expect(written()).toMatchObject({ parts: { [part]: { hidden: true } }, materials: { [material]: { color: '#800000', transparency: 'blend', opacity: 0.5 } } });
  studio.undo();
  studio.undo();
  expect(written()).not.toHaveProperty('materials');

  // One game can have its own, and the entry goes with the last change.
  studio.choose('minecraft');
  studio.adjust('parts', part, { hidden: false });
  expect(studio.doc!.games.minecraft).toEqual({ parts: { [part]: null } });
  studio.choose('');
  studio.adjust('parts', part, { hidden: false });
  expect(written()).not.toHaveProperty('parts');
});

test('a duplicated material can be metal, and toggles draw it', async () => {
  await studio.open(filesOf('robin'), 'robin');
  const material = studio.model!.materials[0]!.name;
  const count = studio.model!.materials.length;
  studio.adjust('materials', material, { color: '#800000' });
  const chrome = studio.copyMaterial(material);
  studio.adjust('materials', chrome, { color: null, shading: 'metal' });
  expect(studio.model!.materials.at(-1)).toMatchObject({ name: chrome, shading: 'metal' });
  expect(studio.model!.materials.at(-1)!.texture).toBe(studio.model!.images.length - 1);
  studio.edit((manifest) => {
    manifest.toggles.Chrome = { ...document.blank('toggles'), materials: { [material]: chrome } };
  });
  expect(studio.problems.filter(({ fatal }) => fatal)).toEqual([]);
  expect(written()).toMatchObject({ materials: { [chrome]: { copy: material, shading: 'metal' } } });
  studio.removeMaterial(chrome);
  expect(studio.model!.materials).toHaveLength(count);
  expect(studio.manifest!.toggles.Chrome!.materials).toEqual({});
});

test('a texture of the author takes the place of the one in the model', async () => {
  await studio.open(filesOf('robin'), 'robin');
  const material = studio.model!.materials[0]!.name;
  const png = Uint8Array.from(atob('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg=='), (sign) => sign.charCodeAt(0));
  studio.addTexture(material, { name: 'eyes.png', bytes: png });
  const { texture } = studio.model!.materials[0]!;
  expect([studio.manifest!.materials[material]!.texture, studio.model!.images[texture!]!.slice(0, 2)]).toEqual(['textures/eyes.png', [1, 1]]);
  const [, , before] = studio.model!.images[texture!]!;
  studio.adjust('materials', material, { glow: '#ffffff' });
  expect(studio.model!.images[0]![2]).toBe(before);
  studio.adjust('materials', material, { hue: 90 });
  expect(studio.model!.images[0]![2]).not.toBe(before);
  // The file leaves with the last mention.
  studio.adjust('materials', material, document.blank('materials'));
  expect(Object.keys(studio.doc!.files)).toEqual(['robin.glb']);
});

test('the eye of a part switches the toggles that decide about it, both ways', async () => {
  await studio.open(filesOf('robin'), 'robin');
  dressUp();
  studio.edit((manifest) => void (manifest.toggles.Bare = { ...document.blank('toggles'), hide: ['Body'] }));
  const isShown = (part: string) => studio.isShown(part, studio.model!.parts.find(({ name }) => name === part)!.optional);
  const press = (part: string) => studio.setShown(part, !isShown(part));

  expect([studio.worn.Hat, isShown('hat')]).toEqual([false, false]);
  press('hat');
  expect([studio.worn.Hat, isShown('hat')]).toEqual([true, true]);
  press('hat');
  expect([studio.worn.Hat, isShown('hat')]).toEqual([false, false]);
  // Nothing of that is a change of the avatar.
  expect(studio.manifest!.parts).toEqual({});

  // A toggle that hides a part goes off for it to come back.
  studio.wear('Bare', true);
  expect(isShown('Body')).toBe(false);
  press('Body');
  expect([studio.worn.Bare, isShown('Body')]).toEqual([false, true]);
  // Without a toggle that shows it, a part goes for good.
  press('Body');
  expect([studio.manifest!.parts.Body, isShown('Body')]).toEqual([{ hidden: true }, false]);
  press('Body');
  expect([studio.manifest!.parts, isShown('Body')]).toEqual([{}, true]);
});
