<script lang="ts">
  // A share in percent. It reports where the player let go, because every change is saved.
  interface Props {
    label: string;
    /** 1 is 100 percent. */
    value: number;
    min?: number;
    max?: number;
    step?: number;
    onchange: (value: number) => void;
    /** Hears every value on the way, for a preview. */
    oninput?: (value: number) => void;
  }
  let { label, value, min = 0, max = 1, step = 0.05, onchange, oninput }: Props = $props();
  let dragged = $state<number>();
  const shown = $derived(dragged ?? value);
</script>

<div>
  <input
    type="range"
    aria-label={label}
    {min}
    {max}
    {step}
    value={shown}
    style:--full="{((shown - min) / (max - min)) * 100}%"
    oninput={(event) => ((dragged = event.currentTarget.valueAsNumber), oninput?.(dragged))}
    onchange={(event) => ((dragged = undefined), onchange(event.currentTarget.valueAsNumber))}
  />
  <output>{Math.round(shown * 100)}%</output>
</div>

<style>
  div {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    max-width: 280px;
  }

  input {
    height: 16px;
    padding: 0;
    appearance: none;
    background: linear-gradient(var(--text), var(--text)) no-repeat 0 / var(--full) 2px, linear-gradient(var(--fill), var(--fill)) no-repeat center / 100% 2px;
    background-position-y: center;
    box-shadow: none;

    &::-webkit-slider-thumb {
      width: 8px;
      height: 16px;
      appearance: none;
      border-radius: 2px;
      background: var(--text);
    }
  }

  output {
    flex: none;
    width: 34px;
    color: var(--dim);
    text-align: right;
  }
</style>
