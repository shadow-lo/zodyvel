<script lang="ts">
  import { wd } from '../../../widgets/data-core.svelte';
  import { agendaPanel, type PlanLine } from '../../panel-view';
  import Num from './Num.svelte';

  let { cards }: { cards: boolean } = $props();
  const p = $derived(agendaPanel(wd.now, wd.today?.events ?? []));
</script>

{#snippet plans(title: string, list: PlanLine[])}
  {#if list.length}
    <div class="sub">{title}</div>
    {#each list as e (e.id)}<div class="plan0"><time>{e.time}</time><span class="grow"><b>{e.title}</b>{#if e.length}<small>{e.length}</small>{/if}</span></div>{/each}
  {/if}
{/snippet}

{#if cards}
  <div class="card">
    <div class="rowx">
      <span class="grow"><small>{p.lead ? 'Sıradaki' : p.weekday}</small><b class="t15">{p.lead?.title ?? 'Bugün boş'}</b><small>{p.lead?.when ?? 'Yaklaşan plan yok'}</small></span>
      <Num text={String(p.day)} dot={5} />
    </div>
  </div>
  {#if p.later.length || p.tomorrow.length}<div class="card tight6">{@render plans('Sonra', p.later)}{@render plans('Yarın', p.tomorrow)}</div>{/if}
{:else}
  <div class="hero">
    <div class="rowx top"><Num text={String(p.day)} dot={9} big /><span class="grow"><b class="t15">{p.weekday}</b><small>{p.month}</small></span></div>
    <span class="grow gap16"><b class="t15">{p.lead?.title ?? 'Bugün boş'}</b><small>{p.lead?.when ?? 'Yaklaşan plan yok'}</small></span>
  </div>
  {#if p.later.length || p.tomorrow.length}<div class="end6">{@render plans('Sonra', p.later)}{@render plans('Yarın', p.tomorrow)}</div>{/if}
{/if}
