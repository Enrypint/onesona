<script lang="ts">
  import { boneName } from '../bones';
  import { studio } from '../studio.svelte';
  import Picker from './Picker.svelte';

  interface Props {
    label: string;
    value?: string;
    caption?: string;
    /** Lists the bones that do not belong to the human skeleton first: ears, tails and hair. */
    loose?: boolean;
    onpick: (bone: string) => void;
  }
  let { label, value, caption, loose = false, onpick }: Props = $props();

  const options = $derived.by(() => {
    const bones = studio.model?.bones ?? [];
    const human = bones.filter((bone) => bone.human).map((bone) => ({ value: bone.human!, label: boneName(bone.human!), note: bone.name === bone.human ? '' : bone.name }));
    const others = bones
      .filter((bone) => bone.name && !bone.human && !(bone.name in studio.manifest!.props))
      .map((bone) => ({ value: bone.name, note: startsChain(bone.parent) ? 'chain' : '' }))
      .sort((a, b) => Number(b.note === 'chain') - Number(a.note === 'chain'));
    const unique = new Map([...(loose ? [...others, ...human] : [...human, ...others])].map((option) => [option.value, option]));
    return [...unique.values()];

    /** A loose bone on a human one is where something that can swing begins. */
    function startsChain(parent: number | null) {
      return loose && parent !== null && bones[parent]!.human !== null;
    }
  });
</script>

<Picker {label} {value} {caption} {options} {onpick} onpoint={(bone) => studio.point(bone ? 'bone' : undefined, bone)} />
