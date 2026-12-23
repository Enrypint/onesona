// The engine from crates/sona-wasm, with types for the JSON it speaks.
import init, { humanBones, manifest, patch, Package, Preview } from '../build/engine/sona_wasm.js';

export { init, humanBones, Package, Preview };

export type Vector = [number, number, number];
export type Trigger = 'damaged' | 'dying' | 'attacking' | 'killing' | 'dead' | 'lowHealth' | 'burning' | 'sleeping';

export interface Look {
  show: string[];
  hide: string[];
  materials: Record<string, string>;
  shapes: Record<string, number>;
}

export interface Toggle extends Look {
  on: boolean;
}

export interface Reaction extends Look {
  on: Trigger;
  tier?: 'small' | 'big' | null;
  seconds: number;
  play: string[];
}

export interface Prop {
  model: string;
  bone: string;
  position: Vector;
  rotation: Vector;
  scale: number;
}

export interface Spring {
  bone: string;
  stiffness: number;
  drag: number;
  gravity: number;
  radius: number;
}

export interface Manifest {
  id: string;
  name: string;
  version: string;
  authors: string[];
  license: string;
  model: string;
  props: Record<string, Prop>;
  springs: Record<string, Spring>;
  toggles: Record<string, Toggle>;
  reactions: Record<string, Reaction>;
}

export type Patch = { [key: string]: unknown };

/** What the engine made of the model and its props. */
export interface Model {
  parts: { name: string; material: number; triangles: number; optional: boolean }[];
  materials: Material[];
  images: [width: number, height: number][];
  shapes: string[];
  bones: { name: string; parent: number | null; human: string | null }[];
  /** First bone of every spring chain, the model's own ones first. */
  springs: number[];
}

export interface Material {
  name: string;
  color: [number, number, number, number];
  emissive: Vector;
  texture: number | null;
  emissiveTexture: number | null;
  normalTexture: number | null;
  cutoff: number;
  blend: boolean;
  doubleSided: boolean;
  shading: 'lit' | 'toon' | 'unlit';
}

export interface Problem {
  at: string[];
  message: string;
  fatal: boolean;
}

/** Applies a merge patch and writes out every default. */
export const complete = (base: unknown, changes: Patch = {}): Manifest =>
  JSON.parse(manifest(JSON.stringify(base), JSON.stringify(changes)));

/** The merge patch that turns `base` into `edited`. */
export const difference = (base: unknown, edited: unknown): Patch =>
  JSON.parse(patch(JSON.stringify(base), JSON.stringify(edited)));

/** Finds a bone the way the engine does: by its human name, then by its name in the file. */
export function boneIndex(model: Model, name: string) {
  const human = model.bones.findIndex((bone) => bone.human === name);
  return human >= 0 ? human : model.bones.findIndex((bone) => bone.name === name);
}
