// Names of the human bones for people. Avatars and games know them as `leftHand`.
import { humanBones } from './engine';
import { language } from './words.svelte';

/** Russian names of what comes once, and of what comes on each side with the gender that `левый` takes. */
const MIDDLE: Record<string, string> = {
  hips: 'таз',
  spine: 'поясница',
  chest: 'грудь',
  upperChest: 'верх груди',
  neck: 'шея',
  head: 'голова',
  jaw: 'челюсть',
};
const SIDES = { left: ['левый', 'левая', 'левое', 'левые'], right: ['правый', 'правая', 'правое', 'правые'] };
const PAIRED: [end: string, gender: number, name: string][] = [
  ['Eye', 0, 'глаз'],
  ['UpperLeg', 2, 'бедро'],
  ['LowerLeg', 1, 'голень'],
  ['Foot', 1, 'стопа'],
  ['Toes', 3, 'пальцы ноги'],
  ['Shoulder', 1, 'ключица'],
  ['UpperArm', 2, 'плечо'],
  ['LowerArm', 2, 'предплечье'],
  ['Hand', 1, 'кисть'],
];
const FINGERS: Record<string, string> = {
  Thumb: 'большой палец',
  Index: 'указательный палец',
  Middle: 'средний палец',
  Ring: 'безымянный палец',
  Little: 'мизинец',
};
const JOINTS = { Thumb: ['Metacarpal', 'Proximal', 'Distal'], other: ['Proximal', 'Intermediate', 'Distal'] };

/** The name of the same bone on the other side of the body, or the same name if it does not say a side. */
export function mirrored(name: string): string {
  const words: Record<string, string> = { left: 'right', right: 'left', Left: 'Right', Right: 'Left', LEFT: 'RIGHT', RIGHT: 'LEFT', L: 'R', R: 'L', l: 'r', r: 'l' };
  const other = name.replace(/left|right|Left|Right|LEFT|RIGHT/g, (side) => words[side]!);
  // A letter tells the side where it stands alone, as in `Ear.L`, or at the end of a word, as in `EarL`.
  return other === name ? name.replace(/(?<![A-Za-z])[LRlr](?![A-Za-z])|(?<=[a-z])[LR](?![a-z])/g, (side) => words[side]!) : other;
}

/** The name of a bone as people say it. Bones that are not human keep the name from the model. */
export function boneName(bone: string): string {
  if (!humanBones().includes(bone)) return bone;
  const [, side, part] = /^(left|right)(.+)$/.exec(bone) ?? [];
  const finger = part && Object.keys(FINGERS).find((finger) => part.startsWith(finger));
  if (language.now === 'en') return bone.replace(/[A-Z]/g, (letter) => ` ${letter.toLowerCase()}`);
  if (!side || !part) return MIDDLE[bone]!;
  const words = SIDES[side as keyof typeof SIDES];
  if (finger) {
    const joint = (finger === 'Thumb' ? JOINTS.Thumb : JOINTS.other).indexOf(part.slice(finger.length)) + 1;
    return `${words[0]} ${FINGERS[finger]} ${joint}`;
  }
  const [, gender, name] = PAIRED.find(([end]) => end === part)!;
  return `${words[gender]} ${name}`;
}
