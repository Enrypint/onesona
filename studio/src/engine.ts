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
  /** Looks with the same name here take each other's place, and only one toggle of them is on. */
  group: string;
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

export interface Part {
  /** Stays away until a look shows it. */
  hidden: boolean;
}

/** What is null here stays as the model has it. Colours are written like `#ff8800`. */
export interface Paint {
  /** Set for a new material, which begins like this one of the model. */
  copy: string | null;
  /** The path of a picture in the package. */
  texture: string | null;
  color: string | null;
  /** In degrees around the colour wheel. */
  hue: number;
  saturation: number;
  brightness: number;
  glow: string | null;
  transparency: 'none' | 'cutout' | 'blend' | null;
  opacity: number | null;
  cutoff: number | null;
  shading: Material['shading'] | null;
  doubleSided: boolean | null;
}

export interface Prop {
  model: string;
  bone: string;
  position: Vector;
  rotation: Vector;
  scale: number;
}

/** One number, or several that are spread evenly from the first bone of a chain to the last. */
export type Along = number | number[];

export interface Limit {
  shape: 'cone' | 'hinge' | 'window';
  angle: Along;
  side: Along;
  rotation: [Along, Along, Along];
}

export interface Spring {
  bone: string;
  skip: string[];
  stiffness: Along;
  drag: Along;
  hold: Along;
  gravity: Along;
  falloff: Along;
  calm: number;
  follow: number;
  radius: Along;
  limit: Limit | null;
  fork: 'first' | 'still' | 'middle';
  end: Vector | null;
  colliders: string[];
}

export interface Collider {
  bone: string;
  shape: 'sphere' | 'capsule' | 'plane';
  radius: number;
  height: number;
  position: Vector;
  rotation: Vector;
  inside: boolean;
}

export interface Manifest {
  id: string;
  name: string;
  version: string;
  authors: string[];
  license: string;
  model: string;
  /** The model's bone for a human one, where names do not tell. Empty means that it has none. */
  bones: Record<string, string>;
  parts: Record<string, Part>;
  materials: Record<string, Paint>;
  props: Record<string, Prop>;
  springs: Record<string, Spring>;
  colliders: Record<string, Collider>;
  toggles: Record<string, Toggle>;
  reactions: Record<string, Reaction>;
}

export type Patch = { [key: string]: unknown };

/** What the engine made of the model and its props. */
export interface Model {
  parts: { name: string; material: number; triangles: number; optional: boolean }[];
  materials: Material[];
  /** The last number stays the same for as long as the picture does. */
  images: [width: number, height: number, id: number][];
  shapes: string[];
  /** One that `moves` has vertices of its own. */
  bones: { name: string; parent: number | null; human: string | null; moves: boolean }[];
}

/** What swings, as the engine sees it. */
export interface Physics {
  springs: Chain[];
  colliders: Record<string, Shape>;
}

export interface Chain {
  /** The entry it comes from. Chains of the model have none, but the settings that would make one. */
  name: string | null;
  settings: Spring | null;
  joints: Joint[];
  colliders: Shape[];
}

export interface Joint {
  bone: number;
  /** Where the bone ends, relative to it. Zero for one that stays still. */
  tail: Vector;
  radius: number;
  /** The bone it hangs on, and the edge of where it may point, relative to that one. */
  holder: number | null;
  reach: Vector[] | null;
}

/** A capsule, a sphere if both ends are the same, or a plane that faces `to`. */
export interface Shape {
  bone: number;
  from: Vector;
  to: Vector;
  radius: number;
  kind: 'outside' | 'inside' | 'plane';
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
  shading: 'lit' | 'toon' | 'unlit' | 'metal';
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
