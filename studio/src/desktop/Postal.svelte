<script lang="ts">
  // POSTAL 2 wears every avatar once all of them are converted.
  import { t } from '../words.svelte';
  import { converting } from './building.svelte';
  import { explain } from './telling';
</script>

<section>
  <button class="action" disabled={converting.running} onclick={() => converting.start()}>{converting.running ? t('Converting') : t('Convert the avatars')}</button>
  <p class="dim">{t('Needed after you add or edit an avatar.')}</p>
  {#each converting.done as avatar (avatar.name)}
    <p>{avatar.error ? `${avatar.name}: ${avatar.error}` : t('{avatar}: done', { avatar: avatar.name })}</p>
  {/each}
  {#if converting.trouble}<p class="bad" role="alert">{explain(converting.trouble)}</p>{/if}
</section>

<style>
  section {
    margin-bottom: 20px;
  }

  p {
    margin-top: 6px;
    overflow-wrap: anywhere;
  }
</style>
