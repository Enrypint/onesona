<script module lang="ts">
  export interface Option {
    value: string;
    label?: string;
    note?: string;
  }
</script>

<script lang="ts">
  // A list to choose from, with a filter when it is long.
  import { flushSync, type Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  import { t } from '../words.svelte';

  interface Props {
    label: string;
    options: Option[];
    value?: string;
    /** Shown instead of the value, for buttons that add something. */
    caption?: string;
    onpick: (value: string) => void;
    onpoint?: (value?: string) => void;
    /** Gets a way to choose from elsewhere, and leaves the list open while the author clicks in the viewport. */
    onopen?: (choose: (value: string) => void) => void;
    /** Looks like plain text with this in it, instead of like a field. */
    children?: Snippet;
  }
  let { label, options, value, caption, onpick, onpoint, onopen, children }: Props = $props();

  let button: HTMLButtonElement;
  let list = $state<HTMLElement>();
  let open = $state(false);
  let filter = $state('');
  let active = $state(0);

  const LONG = 9;
  const title = (option: Option) => option.label ?? option.value;
  const shown = $derived(options.filter((option) => title(option).toLowerCase().includes(filter.toLowerCase())));
  const current = $derived(options.find((option) => option.value === value));

  function ontoggle(event: ToggleEvent) {
    open = event.newState === 'open';
    if (!open) return onpoint?.();
    filter = '';
    onopen?.((value) => pick({ value }));
    active = Math.max(0, options.findIndex((option) => option.value === value));
    // The place depends on the size, and that on the options.
    flushSync();
    const anchor = button.getBoundingClientRect();
    const popup = list!.getBoundingClientRect();
    const below = innerHeight - anchor.bottom > Math.min(popup.height, 260) || anchor.top < popup.height;
    list!.style.top = `${below ? anchor.bottom + 2 : anchor.top - popup.height - 2}px`;
    list!.style.left = `${Math.min(anchor.left, innerWidth - popup.width - 4)}px`;
    list!.querySelector<HTMLElement>('input, [role=listbox]')?.focus();
  }

  function pick(option?: Option) {
    list!.hidePopover();
    button.focus();
    if (option) onpick(option.value);
  }

  /** A list that stays open during clicks in the viewport closes with any other click, and with Escape. */
  function onpointerdown({ target }: PointerEvent) {
    if (open && onopen && !(target instanceof HTMLCanvasElement) && !list!.contains(target as Node) && !button.contains(target as Node)) list!.hidePopover();
  }
  function onescape(event: KeyboardEvent) {
    if (!open || !onopen || event.key !== 'Escape') return;
    event.stopPropagation();
    pick();
  }

  function point(index: number) {
    active = index;
    onpoint?.(shown[index]?.value ?? '');
  }

  function onkeydown(event: KeyboardEvent) {
    const direction = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    event.stopPropagation();
    if (direction) {
      point((active + direction + shown.length) % shown.length);
      list!.querySelectorAll('[role=option]')[active]?.scrollIntoView({ block: 'nearest' });
    } else if (event.key === 'Enter') pick(shown[active]);
    else return;
    event.preventDefault();
  }
</script>

<svelte:window onpointerdowncapture={onpointerdown} onkeydowncapture={onescape} />

<button
  bind:this={button}
  class={{ field: caption === undefined && !children, icon: caption === '', line: children }}
  aria-label={label}
  aria-haspopup="listbox"
  aria-expanded={open}
  onclick={() => list!.togglePopover()}
>
  {#if children}
    {@render children()}
  {:else if caption !== undefined}
    <Icon name="plus" />{caption}
  {:else}
    <span class={["cut", { dim: !current }]}>{current ? title(current) : value || t('Choose')}</span><Icon name="chevron" />
  {/if}
</button>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="popup" popover={onopen ? 'manual' : 'auto'} bind:this={list} {ontoggle} {onkeydown}>
  {#if options.length > LONG}
    <input placeholder={t('Filter')} aria-label={t('Filter {label}', { label })} bind:value={filter} oninput={() => point(0)} />
  {/if}
  <ul role="listbox" aria-label={label} tabindex="-1">
    {#each open ? shown : [] as option, i (option.value)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li
        role="option"
        aria-selected={option.value === value}
        class={{ active: i === active }}
        onpointerenter={() => point(i)}
        onclick={() => pick(option)}
      >
        <span class="cut">{title(option)}</span>
        {#if option.note}<span class="dim">{option.note}</span>{/if}
      </li>
    {:else}
      <li class="dim">{t('Nothing here')}</li>
    {/each}
  </ul>
</div>

<style>
  .field {
    justify-content: space-between;
    width: 100%;
    min-width: 0;
    padding: 0 3px 0 6px;
    background: var(--field);
    box-shadow: inset 0 0 0 1px var(--line);
  }

  .line {
    width: 100%;
    height: 100%;
    padding: 0;
    text-align: left;
  }

  .popup {
    inset: auto;
    width: max-content;
    min-width: 170px;
    max-width: 280px;
    padding: 4px;
  }

  input {
    margin-bottom: 4px;
  }

  ul {
    max-height: 250px;
    overflow-y: auto;
    outline: none;
  }

  li {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    padding: 3px 6px;
  }

  li.active {
    background: var(--hover);
  }

  li[aria-selected='true'] {
    background: var(--accent);
    color: var(--on-accent);

    .dim {
      color: inherit;
    }
  }
</style>
