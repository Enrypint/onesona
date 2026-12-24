import { readFileSync } from 'node:fs';
import { beforeAll, expect, test } from 'vitest';
import { init } from '../src/engine';
import type { Studio } from '../src/studio.svelte';
import { tinyModel } from './model';

let document: typeof import('../src/document');
let studio: Studio;

beforeAll(async () => {
  await init({ module_or_path: readFileSync(new URL('../build/engine/sona_wasm_bg.wasm', import.meta.url)) });
  document = await import('../src/document');
  // The language of this computer does not matter.
  (await import('../src/words.svelte')).language.chosen = 'en';
  studio = new (await import('../src/studio.svelte')).Studio();
  await studio.open({ 'robin.glb': tinyModel() }, 'robin.glb');
  expect(studio.failure).toBe('');
}, 60_000);

/** Adds a prop and a toggle for it. */
function dressUp() {
  studio.addProp('hat.glb', tinyModel('Brim'));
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
  studio.addProp('cape.glb', tinyModel('Cloth'));
  studio.edit((manifest) => void delete manifest.props.cape);
  expect(studio.doc!.files).not.toHaveProperty('props/cape.glb');
  studio.undo();
  expect(studio.doc!.files).toHaveProperty('props/cape.glb');
  expect(studio.model!.parts.map((part) => part.name)).toContain('cape');
});

test('opening another avatar can be undone, and a bad file changes nothing', async () => {
  const before = studio.doc;
  await studio.open({ 'notes.txt': new Uint8Array(4) }, 'notes.txt');
  expect(studio.failure).toContain('notes.txt did not open');
  expect(studio.doc).toBe(before);
  await studio.open({ 'wren.glb': tinyModel() }, 'wren.glb');
  expect(studio.manifest!.name).toBe('wren');
  studio.undo();
  expect(studio.doc).toBe(before);
});

test('problems name their place', () => {
  studio.edit((manifest) => void (manifest.toggles.Lost = { ...document.blank('toggles'), show: ['Cape'] }));
  const problems = studio.avatar.check(studio.doc!);
  const lost = problems.find((problem) => problem.at.includes('Lost'));
  expect(lost).toMatchObject({ at: ['toggles', 'Lost', 'show', 'Cape'], fatal: true });
  expect(problems.map((problem) => problem.at.join('.'))).toContain('model.bones.leftHand');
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
