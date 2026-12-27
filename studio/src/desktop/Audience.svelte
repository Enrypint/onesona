<script lang="ts">
  // Who may see the player's avatar: everybody, only friends who share a code, or nobody.
  import { t } from '../words.svelte';
  import Choice from '../ui/Choice.svelte';
  import type { Settings } from './computer';

  let { now, change }: { now: Settings; change: (patch: Partial<Settings>) => Promise<void> } = $props();

  // Without letters that look like digits.
  const LETTERS = '0123456789ABCDEFGHJKMNPQRSTVWXYZ';
  const SHORTEST = 8;

  const who = $derived(!now.online ? 'nobody' : now.friendsOnly ? 'friends' : 'everybody');
  let isShort = $state(false);
  let isCopied = $state(false);

  function invent() {
    const code = Array.from(crypto.getRandomValues(new Uint8Array(12)), (byte) => LETTERS[byte % LETTERS.length]).join('');
    return code.replace(/(.{4})(?=.)/g, '$1-');
  }

  function choose(who: string) {
    isShort = false;
    if (who === 'nobody') return change({ online: false });
    if (who === 'everybody') return change({ online: true, friendsOnly: false });
    return change({ online: true, friendsOnly: true, code: now.code || invent() });
  }

  function enter(input: HTMLInputElement) {
    const code = input.value.trim();
    isShort = code.replace(/[^\p{L}\p{N}]/gu, '').length < SHORTEST;
    if (!isShort) change({ code });
  }

  async function copy() {
    await navigator.clipboard.writeText(now.code);
    isCopied = true;
    setTimeout(() => (isCopied = false), 2000);
  }
</script>

<div>
  <Choice
    label={t('My avatar is visible to')}
    value={who}
    options={{ everybody: t('Everybody'), friends: t('Friends with a code'), nobody: t('Nobody') }}
    onchange={choose}
  />
  {#if who === 'friends'}
    <div class="code">
      <input aria-label={t('Code')} spellcheck="false" value={now.code} onchange={(event) => enter(event.currentTarget)} />
      <button onclick={copy}>{isCopied ? t('Copied') : t('Copy')}</button>
      <button onclick={() => change({ code: invent() })}>{t('New code')}</button>
    </div>
    {#if isShort}<p class="bad" role="alert">{t('A code needs at least 8 letters or digits.')}</p>{/if}
    <p class="dim">{t('Give this code to your friends. Only players with the same code see each other’s avatars. In Garry’s Mod, nobody sees yours.')}</p>
  {:else if who === 'everybody'}
    <p class="dim">{t('All players who have Onesona see it, and you see theirs.')}</p>
  {:else}
    <p class="dim">{t('Your avatar is not sent to anybody, and you do not see those of others.')}</p>
  {/if}
</div>

<style>
  .code {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-top: 8px;
  }

  input {
    width: 170px;
  }

  p {
    max-width: 62ch;
    margin-top: 6px;
    line-height: 16px;
  }

  .bad {
    color: var(--bad);
  }
</style>
