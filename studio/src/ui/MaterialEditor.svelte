<script lang="ts">
  // What the author changes about one material. Everything else stays as the model has it.
  import type { Material, Paint } from '../engine';
  import { blank } from '../document';
  import { opening } from '../opening.svelte';
  import { studio } from '../studio.svelte';
  import { t } from '../words.svelte';
  import Icon from './Icon.svelte';
  import NumberField from './NumberField.svelte';
  import Picker from './Picker.svelte';
  import Row from './Row.svelte';
  import Switch from './Switch.svelte';

  let { material, onopen }: { material: Material; onopen: (name: string) => void } = $props();

  const PLAIN = blank('materials');
  const name = $derived(material.name);
  const own = $derived(studio.manifest!.materials[name] ?? PLAIN);
  const mode = $derived(material.blend ? 'blend' : material.cutoff ? 'cutout' : 'none');
  const isChanged = $derived(name in studio.manifest!.materials);
  /** Metal shows no picture, so there is none to change. */
  const isMetal = $derived(material.shading === 'metal');

  const at = (field: keyof Paint) => ['materials', name, field];
  /** Edits of one `gesture` undo together. */
  const set = (change: Partial<Paint>, gesture = '') => studio.adjust('materials', name, change, gesture);
  const hex = (color: number[]) => '#' + color.slice(0, 3).map((channel) => Math.round(channel * 255).toString(16).padStart(2, '0')).join('');

  async function replace() {
    const picture = await opening.picture();
    if (picture) studio.addTexture(name, picture);
  }

  /** Paints a small copy of the texture. */
  function thumbnail(canvas: HTMLCanvasElement) {
    const { preview, model } = studio.avatar;
    if (material.texture === null || !preview || !model) return;
    const [width, height] = model.images[material.texture]!;
    const pixels = new ImageData(new Uint8ClampedArray(preview.image(material.texture)), width, height);
    const { width: side } = canvas;
    createImageBitmap(pixels, { resizeWidth: side, resizeHeight: side, resizeQuality: 'medium' }).then((small) => {
      canvas.getContext('2d')!.clearRect(0, 0, side, side);
      canvas.getContext('2d')!.drawImage(small, 0, 0);
    });
  }
</script>

{#snippet undo(field: keyof Paint, label: string)}
  {#if own[field] !== PLAIN[field] && !studio.overrides(at(field))}
    <button class="icon" title={t('As in the model')} aria-label={t('Reset {label}', { label })} onclick={() => set({ [field]: PLAIN[field] })}>
      <Icon name="reset" />
    </button>
  {/if}
{/snippet}

{#snippet color(field: 'color' | 'glow', label: string, value: number[])}
  <Row {label} path={at(field)}>
    <input type="color" aria-label={label} value={own[field] ?? hex(value)} oninput={(event) => set({ [field]: event.currentTarget.value }, field)} />
    {@render undo(field, label)}
  </Row>
{/snippet}

{#snippet number(field: 'hue' | 'saturation' | 'brightness' | 'opacity' | 'cutoff', label: string, value: number, range: [number, number], unit = '%')}
  <Row {label} path={at(field)}>
    <NumberField {label} value={value * (unit === '%' ? 100 : 1)} step={1} {range} {unit} onchange={(value) => set({ [field]: value / (unit === '%' ? 100 : 1) }, field)} />
    {@render undo(field, label)}
  </Row>
{/snippet}

<div class="body">
  {#if !isMetal}
    <Row label={t('Texture')} path={at('texture')}>
      {#if material.texture !== null}
        {#key studio.avatar.model?.images[material.texture]?.[2]}<canvas width="56" height="56" {@attach thumbnail}></canvas>{/key}
      {/if}
      <button onclick={replace}>{material.texture === null ? t('Add') : t('Replace')}</button>
      {@render undo('texture', t('Texture'))}
    </Row>
  {/if}
  {@render color('color', t('Colour'), material.color)}
  {#if !isMetal}
    {@render number('hue', t('Hue'), own.hue, [-180, 180], '°')}
    {@render number('saturation', t('Saturation'), own.saturation, [0, 200])}
    {@render number('brightness', t('Brightness'), own.brightness, [0, 200])}
  {/if}
  {@render color('glow', t('Glow'), material.emissive)}
  <Row label={t('See-through')} path={at('transparency')}>
    <Picker
      label={t('See-through')}
      value={mode}
      options={[
        { value: 'none', label: t('No') },
        { value: 'cutout', label: t('With holes') },
        { value: 'blend', label: t('Like glass') },
      ]}
      onpick={(transparency) => set({ transparency: transparency as Paint['transparency'] })}
    />
    {@render undo('transparency', t('See-through'))}
  </Row>
  {#if mode === 'blend'}{@render number('opacity', t('Opacity'), material.color[3], [0, 100])}{/if}
  {#if mode === 'cutout'}{@render number('cutoff', t('Threshold'), material.cutoff, [1, 99])}{/if}
  <Row label={t('Lighting')} path={at('shading')}>
    <Picker
      label={t('Lighting')}
      value={material.shading}
      options={[
        { value: 'toon', label: t('Toon') },
        { value: 'lit', label: t('Lit') },
        { value: 'unlit', label: t('Unlit') },
        { value: 'metal', label: t('Metal') },
      ]}
      onpick={(shading) => set({ shading: shading as Paint['shading'] })}
    />
    {@render undo('shading', t('Lighting'))}
  </Row>
  <Row label={t('Both sides')} path={at('doubleSided')}>
    <Switch label={t('Both sides')} on={material.doubleSided} onchange={(doubleSided) => set({ doubleSided })} />
    {@render undo('doubleSided', t('Both sides'))}
  </Row>
  {#if !studio.game}
    <div class="all">
      <button onclick={() => onopen(studio.copyMaterial(name))}><Icon name="plus" />{t('Duplicate')}</button>
      {#if own.copy}
        <button onclick={() => (onopen(''), studio.removeMaterial(name))}><Icon name="remove" />{t('Remove')}</button>
      {:else if isChanged}
        <button onclick={() => set(PLAIN)}><Icon name="reset" />{t('All as in the model')}</button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .body {
    --label: 104px;
    padding: 4px 0 8px 12px;
  }

  canvas {
    width: 28px;
    height: 28px;
    margin-right: 4px;
    border-radius: 2px;
    background: var(--field);
  }

  input[type='color'] {
    width: 44px;
    height: 20px;
    padding: 0;
    border: 0;
    border-radius: 2px;
    background: none;
    cursor: default;

    &::-webkit-color-swatch-wrapper {
      padding: 0;
    }
    &::-webkit-color-swatch {
      border: 0;
      border-radius: 2px;
      box-shadow: inset 0 0 0 1px light-dark(#0003, #fff3);
    }
  }

  .all {
    display: flex;
    gap: 4px;
    margin: 4px 0 0 6px;
    color: var(--dim);
  }
</style>
