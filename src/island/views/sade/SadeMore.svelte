<script lang="ts">
  // Sade › "…": çubuğa sığmayan ekranlar, Ara ve Ayarlar. Kutuda hazır olan canlı değer yazar. Seçilen ekranın adı çubukta "…" yerinde durur.
  import './sade.css';
  import { itemName } from '../../../lib/tabbar';
  import { TABS } from '../../../lib/tabs';
  import { moreValue } from '../../../lib/sade';
  import { sourceState } from '../../../lib/sources.svelte';
  import { data, openSettings, type IslandContext } from '../../../lib/store.svelte';
  import TabIcon from '../../parts/TabIcon.svelte';
  import type { IslandShell } from '../../shell/shell.svelte';

  let { s, ctx }: { s: IslandShell; ctx: IslandContext } = $props();
  const COLOR: Record<string, string> = { meters: '#8b7cff', modes: 'var(--teal)', shelf: 'var(--amber)', github: 'var(--red)', pc: 'var(--blue)', apps: 'var(--working)', search: 'var(--accent-soft)' };
  // Süreler dakikalıktır: ekran açık diye saniyelik sayaç kurulmaz.
  const live = $derived({ now: Math.max(data.minute, Date.now()), meters: ctx.meters, mode: ctx.modeRun, shelf: ctx.shelf.length, github: sourceState('github').badge });
  const cells = $derived([
    ...s.sade.grid.map(t => ({ id: t as string, name: t === 'apps' ? 'Sabitler' : itemName(t, TABS.find(x => x.id === t)?.title ?? t), value: moreValue(t, live), go: () => s.pick(t) })),
    ...(s.searchOn ? [{ id: 'search', name: 'Ara', value: '', go: () => s.send({ type: 'search' }) }] : []),
    { id: 'settings', name: 'Ayarlar', value: '', go: openSettings },
  ]);
</script>

<div class="sd">
  <div class="grid">
    {#each cells as c (c.id)}
      <button class="pane" onclick={c.go}>
        <span class="up" style:color={COLOR[c.id] ?? 'var(--text-2)'}>
          {#if c.id === 'search' || c.id === 'settings'}
            <svg viewBox="0 0 24 24" aria-hidden="true">
              {#if c.id === 'search'}<circle cx="11" cy="11" r="6.2" /><path d="m15.6 15.6 4 4" />{:else}<path d="M4 8h9M17 8h3M4 16h3M11 16h9" /><circle cx="15" cy="8" r="2.2" /><circle cx="9" cy="16" r="2.2" />{/if}
            </svg>
          {:else}<TabIcon name={c.id} />{/if}
          <span class="t cut">{c.value}</span>
        </span>
        <b class="cut">{c.name}</b>
      </button>
    {/each}
  </div>
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 7px;
  }
  .pane {
    height: 62px;
    padding: 10px 11px 9px;
    border-radius: 14px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
  }
  .up {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }
  .up .t {
    flex: 0 1 auto;
    font-size: 12px;
  }
  .up :global(svg) {
    flex: none;
    width: 20px;
    height: 20px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .pane b {
    font-size: 12px;
    line-height: 16px;
  }
</style>
