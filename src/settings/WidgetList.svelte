<script lang="ts">
  // Widget seçme listesi: masaüstü ve çekmece aynı satırları çizer, göstergeler ayrı başlıkta durur.
  import { data } from '../lib/store.svelte';
  import { groups } from '../widgets/gauges';
  import { WIDGET_IDS, WIDGET_NAMES, type WidgetId } from '../widgets/model';
  import { go } from './state.svelte';
  import { widgetModules } from '../lib/parts';
  import { hasSecond, missingData } from './widgets.svelte';

  interface Props {
    /** Ekran okuyucuya hangi liste olduğu: "masaüstü", "çekmece". */
    where: string;
    list: readonly string[];
    toggle: (id: WidgetId, on: boolean) => void;
  }
  let { where, list, toggle }: Props = $props();

  const missing = $derived(missingData());
  const listed = $derived(groups(WIDGET_IDS, widgetModules(data.settings), hasSecond() || list.includes('gauge-claude2')));
</script>

{#snippet line(id: WidgetId, name: string, off = false)}
  <div class="line">
    <span>
      {name}
      {#if missing[id]}
        <small>
          {missing[id]}
          {#if id === 'weather'}<button type="button" class="link" onclick={() => go('gunluk', 'gunluk.hava-durumu')}>Hava durumu</button>{/if}
          {#if id === 'limit'}<button type="button" class="link" onclick={() => go('limit', 'limit.claude-limit-kartlari')}>Limit ve kullanım</button>{/if}
        </small>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" data-add={id} aria-label="{WIDGET_NAMES[id]}: {where}" checked={list.includes(id)} disabled={off && !list.includes(id)} onchange={e => toggle(id, e.currentTarget.checked)} />
  </div>
{/snippet}

<div class="list">
  {#each listed.plain as id (id)}{@render line(id, WIDGET_NAMES[id])}{/each}
  <h3>Göstergeler</h3>
  {#each listed.gauges as g (g.id)}{@render line(g.id, g.name, !!g.why)}{/each}
</div>

<style>
  .line {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
    min-height: 40px;
    padding: 4px 0;
  }
  .line + .line {
    border-top: 1px solid var(--line);
  }
  small {
    display: block;
    color: var(--text-3);
    font-size: var(--fs-12);
  }
  h3 {
    margin: 14px 0 4px;
    font-size: var(--fs-13);
    font-weight: 600;
  }
</style>
