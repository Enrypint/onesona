<script lang="ts">
  // Says what will be downloaded, from where and how large it is, before anything is.
  import { t } from '../words.svelte';
  import { open, type Game } from './computer';
  import { games as state, title } from './installing.svelte';
  import { megabytes } from './telling';

  let { games, onagree, oncancel }: { games: Game[]; onagree: () => void; oncancel: () => void } = $props();

  const loaders = $derived(state.downloads(games));
  const total = $derived(loaders.reduce((sum, loader) => sum + loader.size, 0));
  const agreed = (button: HTMLButtonElement) => button.focus();
</script>

<section>
  <p>{t('Sona needs programs by other people that let these games load mods. They come from their authors:')}</p>
  <table>
    <tbody>
      {#each loaders as loader (title(loader))}
        <tr>
          <th scope="row">{title(loader)}</th>
          <td><button class="link" onclick={() => open(title(loader))}>{new URL(loader.page).host}</button></td>
          <td class="number">{megabytes(loader.size)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  <button class="primary" {@attach agreed} onclick={onagree}>{t('Download {size} and install', { size: megabytes(total) })}</button>
  <button onclick={oncancel}>{t('Cancel')}</button>
</section>

<style>
  section {
    padding: 12px 14px 14px;
    background: var(--hover);
  }

  p {
    max-width: 62ch;
  }

  table {
    margin: 8px 0 12px;
    border-collapse: collapse;
  }

  th {
    font-weight: 600;
    text-align: left;
  }

  th,
  td {
    padding: 2px 28px 2px 0;
  }

  .link {
    height: auto;
    padding: 0;
    color: var(--dim);
    text-decoration: underline;
    text-underline-offset: 2px;

    &:hover {
      background: none !important;
    }
  }

  .primary {
    height: 28px;
    margin-right: 4px;
    padding: 0 14px;
  }
</style>
