// The avatar as the engine built it. The stage draws it, the panels read its names.
import { boneName } from './bones';
import { gameIds, seenBy, type Doc, type Files, type Game } from './document';
import { Package, Preview, type Manifest, type Material, type Model, type Physics, type Problem } from './engine';
import { restPose } from './poses';
import { translated } from './words.svelte';

/** A problem, with the game it concerns when it is not a problem everywhere. */
export type Finding = Problem & { game?: Game };

/** Games whose models have a size limit. */
const LIMITED: Game[] = ['garrysmod', 'postal2'];

/** Turns an error of the engine into a sentence for the author. File names at the start keep their case. */
export const sentence = (message: string) =>
  translated(message.replace(/^[a-z](?![\w-]*\.\w)/, (letter) => letter.toUpperCase()).replace(/`(.*?)`/g, '“$1”'));

export class Avatar {
  preview?: Preview;
  model?: Model;
  physics: Physics = { springs: [], colliders: {} };
  /** The bones of somebody whose proportions the avatar takes, or nothing for its own. */
  rest?: Float32Array;
  /** Changes when indices, materials or images have to be read again. */
  version = 0;
  #package = new Package();
  #files: Files = {};
  #description = '';

  /** Builds the avatar anew. Toggles, reactions and springs carry on. */
  load(files: Files, manifest: Manifest) {
    const replaced = this.#take(files);
    if (this.preview) this.preview.change(this.#package, JSON.stringify(manifest));
    else this.preview = new Preview(this.#package, JSON.stringify(manifest), this.rest ?? restPose(), !!this.rest);
    this.physics = JSON.parse(this.preview.physics()) as Physics;
    const description = this.preview.describe();
    if (replaced || description !== this.#description) {
      this.#description = description;
      this.model = JSON.parse(description) as Model;
      this.version++;
    }
  }

  /** Forgets the state of the last avatar. */
  clear() {
    this.preview?.free();
    this.preview = undefined;
  }

  check(doc: Doc): Finding[] {
    this.#take(doc.files);
    const check = (game: Game | ''): Problem[] => {
      const problems: Problem[] = JSON.parse(this.#package.check(JSON.stringify(seenBy(doc, game)), game));
      return problems.map(({ at, message, ...problem }) => {
        const bone = at[0] === 'model' && at[1] === 'bones' && at[2];
        return { ...problem, at, message: sentence(bone ? message.replace(bone, boneName(bone)) : message) };
      });
    };
    const findings: Finding[] = check('');
    const known = new Set(findings.map((problem) => JSON.stringify(problem)));
    for (const game of gameIds) {
      if (!doc.games[game] && !LIMITED.includes(game)) continue;
      const special = check(game).filter((problem) => !known.has(JSON.stringify(problem)));
      findings.push(...special.map((problem) => ({ ...problem, game })));
    }
    return findings;
  }

  /** The average colour of a material where the model uses it, as CSS. */
  swatch({ name, color, texture }: Material): string {
    const { preview, model } = this;
    let average = [1, 1, 1];
    if (texture !== null && preview && model) {
      const corners = preview.triangles('material', name);
      const [width, height] = model.images[texture]!;
      const [vertices, pixels] = [preview.vertices(), preview.image(texture)];
      const wrap = (at: number, size: number) => Math.floor((at - Math.floor(at)) * size);
      const samples = 200;
      const sum = [0, 0, 0, 0];
      for (let i = 0; i < samples; i++) {
        // A material that nothing wears yet is sampled along the diagonal of its image.
        const corner = corners[Math.floor((i / samples) * corners.length)];
        const [u, v] = corner === undefined ? [i / samples, i / samples] : [vertices[corner * 8 + 6]!, vertices[corner * 8 + 7]!];
        const pixel = (wrap(v, height) * width + wrap(u, width)) * 4;
        [0, 1, 2, 3].forEach((k) => (sum[k]! += pixels[pixel + k]!));
      }
      average = sum.map((channel) => channel / samples / 255);
    }
    return `rgb(${[0, 1, 2].map((k) => Math.round(average[k]! * color[k]! * 255)).join(' ')})`;
  }

  /** Gives the engine the files that changed and tells whether there were any. */
  #take(files: Files) {
    if (files === this.#files) return false;
    const old = this.#files;
    for (const path of Object.keys(old)) if (!(path in files)) this.#package.remove(path);
    const changed = Object.keys(files).filter((path) => files[path] !== old[path]);
    for (const path of changed) this.#package.write(path, files[path]!);
    this.#files = files;
    return changed.length > 0;
  }
}
