<script module lang="ts">
  /** Drawn on a 16 by 16 grid with one line width. */
  const PATHS = {
    caret: 'M6 4l4 4-4 4',
    chevron: 'M5 6.5l3 3 3-3',
    plus: 'M8 3.5v9M3.5 8h9',
    remove: 'M4.5 4.5l7 7M11.5 4.5l-7 7',
    grip: 'M6 4v.01M10 4v.01M6 8v.01M10 8v.01M6 12v.01M10 12v.01',
    undo: 'M3 6.5h6.5a3.5 3.5 0 010 7H6M5.8 3.5L2.8 6.5l3 3',
    redo: 'M13 6.5H6.5a3.5 3.5 0 000 7H10M10.2 3.5l3 3-3 3',
    reset: 'M4 5.2a5 5 0 11-1 3.3M3.6 2.5v3h3',
    play: 'M5 3.5l7.5 4.5L5 12.5z',
    stop: 'M4.5 4.5h7v7h-7z',
    sound: 'M2.5 6.2h2.3L8 3.6v8.8L4.8 9.8H2.5zM10.6 6a3 3 0 010 4M12.4 4.2a5.5 5.5 0 010 7.6',
    eye: 'M1.5 8S4 3.8 8 3.8 14.5 8 14.5 8 12 12.2 8 12.2 1.5 8 1.5 8zM8 6.2a1.8 1.8 0 100 3.6 1.8 1.8 0 000-3.6z',
    hidden: 'M1.5 7S4 11 8 11s6.5-4 6.5-4M3.2 9l-1.4 1.8M8 11v2.2M12.8 9l1.4 1.8',
    translate: 'M8 2v12M2 8h12M6.3 3.7L8 2l1.7 1.7M6.3 12.3L8 14l1.7-1.7M3.7 6.3L2 8l1.7 1.7M12.3 6.3L14 8l-1.7 1.7',
    rotate: 'M12.6 5.4a5.3 5.3 0 10.6 3.6M13 2.4v3.2H9.8',
    scale: 'M2.5 8.5h5v5h-5zM9.5 6.5l4-4M10 2.5h3.5V6M5 5.5v-3h3M13.5 8v5.5H10',
    frame: 'M2.5 5.5v-3h3M10.5 2.5h3v3M13.5 10.5v3h-3M5.5 13.5h-3v-3M8 6v4M6 8h4',
    keys: 'M1.5 4h13v8h-13zM4 6.7v.01M6.6 6.7v.01M9.3 6.7v.01M12 6.7v.01M4.5 9.5h7',
    along: 'M2.5 5.5h11M2.5 10.5h11M4.5 3.5v4M11.5 8.5v4',
    bones: 'M4.6 9.3l4.7-4.7M4.6 9.3a1.7 1.7 0 10-1.9 1.9 1.7 1.7 0 102.6 1 1.7 1.7 0 001.4-1.2l4.7-4.7a1.7 1.7 0 101.9-1.9 1.7 1.7 0 10-2.6-1 1.7 1.7 0 00-1.4 1.2',
    problem: 'M8 2.2l6.3 11.3H1.7zM8 6.5v3.2M8 11.6v.01',
    good: 'M3 8.5l3.2 3.2L13 5',
  };
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<svg viewBox="0 0 16 16" aria-hidden="true"><path d={PATHS[name]} /></svg>

<style>
  svg {
    flex: none;
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
