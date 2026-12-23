<script module lang="ts">
  /** The sample avatar, as it is in the repository. */
  const sample = import.meta.glob<string>('../../../avatars/pip/**/*', { query: '?url', import: 'default', eager: true });

  async function readSample() {
    const files = Object.entries(sample).map(async ([path, url]) => {
      const response = await fetch(url);
      return [path.replace('../../../avatars/pip/', ''), await response.bytes()] as const;
    });
    return Object.fromEntries(await Promise.all(files));
  }
</script>

<script lang="ts">
  import { open, openFile, openFolder } from '../commands';
</script>

<div class="start">
  <h1>Open an avatar</h1>
  <p>Drop a .vrm, .glb, .sona or a folder anywhere, or choose one. It stays on this computer.</p>
  <button class="primary" onclick={openFile}>Choose a file</button>
  <button onclick={openFolder}>Choose a folder</button>
  {#if Object.keys(sample).length}
    <button onclick={() => open(readSample(), 'Pip')}>Try the sample, Pip</button>
  {/if}
</div>

<style>
  .start {
    position: absolute;
    left: 24px;
    bottom: 24px;
    white-space: nowrap;
  }

  h1 {
    font-size: var(--display);
    line-height: 26px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }

  p {
    width: 300px;
    margin: 4px 0 14px;
    white-space: normal;
  }

  button {
    height: 26px;
    margin-right: 4px;
  }

  button:not(.primary):hover {
    background: var(--panel);
  }
</style>
