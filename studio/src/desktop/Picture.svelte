<script lang="ts">
  // A square picture from the player's own files, or the first letter of the name.
  let { load, name, size = 46 }: { load?: () => Promise<ArrayBuffer>; name: string; size?: number } = $props();
  let url = $state('');

  $effect(() => {
    load?.().then((bytes) => bytes.byteLength && (url = URL.createObjectURL(new Blob([bytes]))));
    return () => URL.revokeObjectURL(url);
  });
</script>

<span class="picture" style:--size="{size}px" aria-hidden="true">
  {#if url}<img src={url} alt="" />{:else}{name[0]}{/if}
</span>

<style>
  .picture {
    display: grid;
    flex: none;
    place-items: center;
    width: var(--size);
    height: var(--size);
    border-radius: 2px;
    overflow: hidden;
    background: var(--fill);
    font-size: calc(var(--size) * 0.44);
    font-weight: 600;
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: top;
  }
</style>
