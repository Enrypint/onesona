<script lang="ts">
  // A number to type, or to drag sideways as in Blender. With a range it shows how full it is.
  interface Props {
    value: number;
    label: string;
    step?: number;
    range?: [min: number, max: number];
    unit?: string;
    onchange: (value: number) => void;
  }
  let { value, label, step = 0.01, range, unit = '', onchange }: Props = $props();

  let input: HTMLInputElement;
  let typing = $state(false);
  let drag: { x: number; value: number; moved: boolean } | undefined;

  const digits = $derived(Math.max(0, -Math.floor(Math.log10(step))));
  const [min, max] = $derived(range ?? [-Infinity, Infinity]);
  /** The bar begins at zero, or at the end that is nearest to it. */
  const zero = $derived(Math.min(max, Math.max(min, 0)));
  const [from, full] = $derived(range ? [zero, value].sort((a, b) => a - b).map((at) => ((at - min) / (max - min)) * 100) : [0, 0]) as [number, number];

  function set(next: number) {
    const limited = Number(Math.min(max, Math.max(min, next)).toFixed(digits));
    if (limited !== value && !Number.isNaN(limited)) onchange(limited);
  }

  function type() {
    set(parseFloat(input.value.replace(',', '.')));
    typing = false;
    input.value = value.toFixed(digits) + unit;
  }

  function onpointerdown(event: PointerEvent) {
    if (typing || event.button !== 0) return;
    event.preventDefault();
    input.setPointerCapture(event.pointerId);
    drag = { x: event.clientX, value, moved: false };
  }

  function onpointermove(event: PointerEvent) {
    if (!drag) return;
    const distance = event.clientX - drag.x;
    drag.moved ||= Math.abs(distance) > 2;
    const perPixel = range ? (max - min) / input.clientWidth : step;
    if (drag.moved) set(drag.value + distance * perPixel * (event.shiftKey ? 0.1 : 1));
  }

  function onpointerup() {
    if (drag && !drag.moved) {
      typing = true;
      input.focus();
      input.select();
    }
    drag = undefined;
  }

  function onkeydown(event: KeyboardEvent) {
    const direction = { ArrowUp: 1, ArrowDown: -1 }[event.key];
    if (direction) set(value + direction * step * (event.shiftKey ? 10 : 1));
    else if (event.key === 'Enter') (type(), input.blur());
    else if (event.key === 'Escape') ((input.value = String(value)), input.blur());
    else return void (typing = true);
    event.preventDefault();
    event.stopPropagation();
  }
</script>

<input
  bind:this={input}
  role="spinbutton"
  inputmode="decimal"
  aria-label={label}
  aria-valuenow={value}
  value={value.toFixed(digits) + unit}
  class={{ typing }}
  style:--from="{from}%"
  style:--full="{full}%"
  onblur={type}
  onfocus={() => input.select()}
  onlostpointercapture={() => (drag = undefined)}
  {onpointerdown}
  {onpointermove}
  {onpointerup}
  {onkeydown}
/>

<style>
  input {
    text-align: right;
    cursor: ew-resize;
    background: linear-gradient(90deg, transparent var(--from), var(--fill) var(--from) var(--full), transparent var(--full)) var(--field);
  }

  input.typing {
    cursor: text;
    background: var(--field);
  }
</style>
