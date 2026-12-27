<script lang="ts">
  import type { Snippet } from 'svelte';
  import { boneName } from '../bones';
  import { studio } from '../studio.svelte';
  import Picker from './Picker.svelte';
  import { t } from '../words.svelte';

  interface Props {
    label: string;
    value?: string;
    caption?: string;
    /** Lists the bones that do not belong to the human skeleton first: ears, tails and hair. */
    loose?: boolean;
    /** Asks for a bone of the model by its own name, or for none. */
    raw?: boolean;
    onpick: (bone: string) => void;
    children?: Snippet;
  }
  let { label, value, caption, loose = false, raw = false, onpick, children }: Props = $props();

  const bones = $derived(studio.model?.bones ?? []);
  /** To the engine, props are bones as well, and so are the nodes that hold a mesh next to its skeleton. */
  const own = $derived(bones.filter((bone) => bone.name && studio.isBone(bone)));

  /** Answers in the name of the list, while that is open. */
  let answer = $state.raw<(bone: string) => void>();

  const options = $derived.by(() => {
    // There is one such list for every human bone, so they wait until they are opened.
    if (raw && !answer) return [];
    if (raw) {
      const known = own.map((bone) => ({ value: bone.name, note: bone.human ? boneName(bone.human) : '' }));
      return unique([{ value: '', label: t('None') }, ...known.sort((a, b) => Number(!!a.note) - Number(!!b.note))]);
    }
    const human = bones.filter((bone) => bone.human).map((bone) => ({ value: bone.human!, label: boneName(bone.human!), note: bone.name === bone.human ? '' : bone.name }));
    const others = own
      .filter((bone) => !bone.human)
      .map((bone) => ({ value: bone.name, note: startsChain(bone.parent) ? t('chain') : '' }))
      .sort((a, b) => Number(!!b.note) - Number(!!a.note));
    return unique(loose ? [...others, ...human] : [...human, ...others]);

    /** A loose bone on a human one is where something that can swing begins. */
    function startsChain(parent: number | null) {
      return loose && parent !== null && bones[parent]!.human !== null;
    }
  });

  const unique = <T extends { value: string }>(options: T[]) => [...new Map(options.map((option) => [option.value, option])).values()];

  $effect(() => {
    if (!answer) return;
    const left = new Set(options.map((option) => option.value));
    const names = bones.map((bone) => (raw ? bone.name : (bone.human ?? bone.name)));
    // Of several bones with one name, the engine takes the first.
    studio.picking = { bones: names.map((name) => (name && left.delete(name) ? name : undefined)), value, pick: answer };
    return () => (studio.picking = undefined);
  });

  function onpoint(bone?: string) {
    if (bone === undefined) answer = undefined;
    studio.point(bone ? 'bone' : undefined, bone);
  }
</script>

<Picker {label} {value} {caption} {options} {onpick} onopen={(choose) => (answer = choose)} {onpoint} {children} />
