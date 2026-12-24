<script lang="ts">
  // Whether others see the player's avatar, and through which server. Nothing is sent without an address.
  import { t } from '../words.svelte';

  let { address, onchange }: { address: string; onchange: (address: string) => void } = $props();
</script>

<div class="row">
  <span>{t('Relay')}</span>
  <div>
    <input
      type="url"
      aria-label={t('Address of the relay')}
      placeholder="https://"
      spellcheck="false"
      value={address}
      onchange={(event) => onchange(event.currentTarget.value.trim())}
    />
    <p class="dim">
      {t('Players who use the same relay see your avatar when you meet in a game, and you see theirs. The relay gets your avatar, what it wears, its size, what happens to you in the game, and scrambled ids of you and the players near you. Without an address nothing is sent.')}
    </p>
  </div>
</div>

<style>
  input {
    max-width: 380px;
  }

  p {
    max-width: 62ch;
    margin-top: 6px;
    line-height: 16px;
  }
</style>
