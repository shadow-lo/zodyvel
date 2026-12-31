<script lang="ts">
  // Düzenlerken eklenebilecek widget'lar (masaüstü çubuğu ve çekmecenin altı). Göstergeler kendi başlıkları altındadır;
  // modülü kapalı olan eklenemez, nedeni yazar.
  import { wd } from './data-core.svelte';
  import { groups } from './gauges';
  import { WIDGET_NAMES, type WidgetId } from './model';
  import { second } from './rail/ai';

  let { ids, add }: { ids: readonly WidgetId[]; add: (id: WidgetId) => void } = $props();
  const two = $derived(!!wd.rail && second({ prefs: wd.rail, accounts: wd.limits, agents: wd.agents, now: wd.now }));
  const list = $derived(groups(ids, { agents: wd.agentsOn, system: wd.systemOn, noAi: wd.noAi }, two));
  const reasons = $derived([...new Set(list.gauges.flatMap(g => g.why ?? []))]);
</script>

<div class="add" role="group" aria-label="Widget ekle">
  {#each list.plain as id (id)}<button type="button" onclick={() => add(id)}>+ {WIDGET_NAMES[id]}</button>{/each}
  {#if list.gauges.length}
    <div class="group" role="group" aria-label="Göstergeler">
      <b>Göstergeler</b>
      {#each list.gauges as g (g.id)}<button type="button" disabled={!!g.why} title={g.why} aria-label="{WIDGET_NAMES[g.id]}: ekle" onclick={() => add(g.id)}>+ {g.name}</button>{/each}
      {#each reasons as why (why)}<small>{why}</small>{/each}
    </div>
  {/if}
</div>

<style>
  .add,
  .group {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .add {
    min-width: 0;
  }
  .group {
    flex-basis: 100%;
  }
  b {
    margin-right: 4px;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-2);
  }
  small {
    font-size: 11.5px;
    color: var(--text-3);
  }
  button {
    flex: none;
    height: 30px;
    padding: 0 12px;
    border: 0;
    border-radius: 15px;
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: 12.5px;
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
  }
  button:hover:enabled {
    background: var(--surface-3);
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
