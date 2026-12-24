<script lang="ts">
  // POSTAL 2 wears every avatar once all of them are converted.
  import { t } from '../words.svelte';
  import { converting } from './building.svelte';
  import { explain } from './telling';
</script>

<button class="action wide" disabled={converting.running} onclick={() => converting.start()}>
  {converting.running ? t('Converting') : t('Convert all avatars')}
</button>
<p class="dim">{t('Again whenever an avatar is new or changed. Clothes can be switched in the game.')}</p>
{#each converting.done as avatar (avatar.name)}
  <p>{avatar.error ? `${avatar.name}: ${avatar.error}` : t('{avatar} is ready.', { avatar: avatar.name })}</p>
{/each}
{#if converting.trouble}<p class="bad" role="alert">{explain(converting.trouble)}</p>{/if}
