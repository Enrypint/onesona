<script lang="ts">
  import { open, openFile, openFolder } from '../commands';
  import { readSample, samples } from '../samples';
  import { t } from '../words.svelte';
</script>

<div class="start">
  <h1>{t('Open an avatar')}</h1>
  <p>{t('Drop a .vrm, .glb, .sona or a folder anywhere, or choose one. It stays on this computer.')}</p>
  <button class="primary" onclick={openFile}>{t('Choose a file')}</button>
  <button onclick={openFolder}>{t('Choose a folder')}</button>
  <p class="samples">
    {t('Or try a sample:')}
    {#each samples as { name, folder } (name)}<button onclick={() => open(readSample(folder), name)}>{name}</button>{/each}
  </p>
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

  .samples {
    margin: 10px 0 0;
  }

  button {
    height: 26px;
    margin-right: 4px;
  }

  button:not(.primary):hover {
    background: var(--panel);
  }
</style>
