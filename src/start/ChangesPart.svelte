<script lang="ts">
  // Değişiklikler: commitlenmemiş ya da gönderilmemiş iş kalan depolar (hiç yoksa WidgetBody durumu yazar). Yalnız ad ve sayı; ayrıntı ve commit adada.
  import type { ChangesCard } from './cards';
  import { onIsland, sd, toIsland } from './data.svelte';

  let { card, large }: { card: ChangesCard; large: boolean } = $props();
  const rows = $derived(card.rows.slice(0, large ? 3 : 2));
  const more = $derived(card.rows.length - rows.length);
</script>

{#if large}<h3 class="s-cut">{card.title} {card.sub}</h3>{/if}
<div class="list" class:large>
  {#each rows as r, i (i)}
    <button data-nav {...toIsland('github')}><span class="s-cut">{r.name}</span><em>{r.value}</em></button>
  {/each}
</div>
{#if large && !sd.closedTabs.has('github')}<button class="s-btn low" data-nav onclick={() => onIsland('github')}>{more > 0 ? `${more} depo daha, adada gör` : 'Adada gör'}</button>{/if}

<style>
  h3 {
    flex: none;
    margin: 0 0 9px;
    font-size: 15px;
    font-weight: 620;
    line-height: 1.3;
  }
  .list {
    margin: auto -8px;
    display: grid;
    gap: 1px;
  }
  .list.large {
    margin-top: 0;
  }
  .list button {
    width: 100%;
    min-width: 0;
    height: 31px;
    padding: 0 8px;
    border-radius: 9px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    color: var(--text);
    font-size: 13px;
    text-align: left;
  }
  .list button:hover {
    background: var(--surface-2);
  }
  .list span {
    min-width: 40px;
  }
  em {
    flex-shrink: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--text-2);
    font-size: 12.5px;
    font-style: normal;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .low {
    align-self: flex-start;
    flex: none;
    margin-top: auto;
    height: 28px;
  }
</style>
