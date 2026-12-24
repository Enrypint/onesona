// A plain human skeleton in a T-pose and the poses to test avatars with. It plays the part of a game's character.
import { Euler, Matrix4, Quaternion, Vector3 } from 'three';
import { humanBones, type Vector } from './engine';
import type { Words } from './words.svelte';

/** Bone, parent and offset from the parent in metres. Y is up, the character faces +Z and its left is +X. */
const SKELETON: [name: string, parent: string, offset: Vector][] = [
  ['hips', '', [0, 0.95, 0]],
  ['spine', 'hips', [0, 0.1, 0]],
  ['chest', 'spine', [0, 0.15, 0]],
  ['neck', 'chest', [0, 0.25, 0]],
  ['head', 'neck', [0, 0.1, 0]],
  ...(['left', 'right'] as const).flatMap((side): [string, string, Vector][] => {
    const out = side === 'left' ? 1 : -1;
    return [
      [`${side}UpperArm`, 'chest', [0.17 * out, 0.2, 0]],
      [`${side}LowerArm`, `${side}UpperArm`, [0.28 * out, 0, 0]],
      [`${side}Hand`, `${side}LowerArm`, [0.26 * out, 0, 0]],
      [`${side}UpperLeg`, 'hips', [0.09 * out, -0.03, 0]],
      [`${side}LowerLeg`, `${side}UpperLeg`, [0, -0.42, 0]],
      [`${side}Foot`, `${side}LowerLeg`, [0, -0.42, 0]],
    ];
  }),
];

interface Pose {
  /** Turns relative to the parent bone, in radians around X, Y and Z. */
  turns: Record<string, Vector>;
  /** How far the hips are above their rest height. */
  lift?: number;
}

const both = (part: string, [x, y, z]: Vector) => ({ [`left${part}`]: [x, y, z], [`right${part}`]: [x, -y, -z] }) as Pose['turns'];
const HANGING = { ...both('UpperArm', [0, 0, -1.3]), ...both('LowerArm', [0, -0.25, 0]) };

export const POSE_NAMES = { stand: 'Stand', walk: 'Walk', run: 'Run', sit: 'Sit', wave: 'Wave', fall: 'Fall', 't-pose': 'T-pose' } as const satisfies Record<string, Words>;
export type PoseName = keyof typeof POSE_NAMES;

/** What the engine does by itself, at a speed in metres per second. */
export const STANCES: Partial<Record<PoseName, { speed: number; airborne: boolean }>> = {
  stand: { speed: 0, airborne: false },
  walk: { speed: 1.4, airborne: false },
  run: { speed: 3.6, airborne: false },
  fall: { speed: 0, airborne: true },
};

const POSES: Partial<Record<PoseName, (time: number) => Pose>> = {
  sit: () => ({
    lift: -0.45,
    turns: {
      ...both('UpperLeg', [-1.5, 0.1, 0]),
      ...both('LowerLeg', [1.5, 0, 0]),
      ...both('UpperArm', [-0.35, 0, -1.35]),
      ...both('LowerArm', [0, -0.9, -0.3]),
    },
  }),
  wave: (time) => ({
    turns: {
      ...HANGING,
      rightUpperArm: [0, 0, -0.35],
      rightLowerArm: [0, 0.2, -1.1 + 0.4 * Math.sin(time * 8)],
      head: [0, 0, 0.08],
    },
  }),
  't-pose': () => ({ turns: {} }),
};

/** Matrices of all human bones, as the engine takes them. An empty result leaves the avatar to its stance. */
export function pose(name: PoseName, time: number, armsForward: boolean): Float32Array {
  if (armsForward) return place({ ...both('UpperArm', [0, -1.25, -0.3]), ...both('LowerArm', [0, -0.35, 0.25]) }, 0);
  const { turns, lift = 0 } = POSES[name]?.(time) ?? {};
  return turns ? place(turns, lift) : new Float32Array();
}

export const restPose = () => place({}, 0);

function place(turns: Pose['turns'], lift: number): Float32Array {
  const order = humanBones();
  const placed = new Map<string, Matrix4>();
  const matrices = new Float32Array(order.length * 16).fill(NaN);
  for (const [name, parent, offset] of SKELETON) {
    const turn = new Quaternion().setFromEuler(new Euler(...(turns[name] ?? [0, 0, 0])));
    const position = new Vector3(...offset);
    if (!parent) position.y += lift;
    const matrix = new Matrix4().compose(position, turn, new Vector3(1, 1, 1));
    if (parent) matrix.premultiply(placed.get(parent)!);
    placed.set(name, matrix);
    matrices.set(matrix.elements, order.indexOf(name) * 16);
  }
  return matrices;
}
