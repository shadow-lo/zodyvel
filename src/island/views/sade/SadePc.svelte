<script lang="ts">
  // Sade › Bilgisayar: üç halka (pili olmayanda Pil yerine GPU); basınca Görev Yöneticisi.
  import './sade.css';
  import { percent } from '../../../lib/format';
  import { openTaskManager, type IslandContext } from '../../../lib/store.svelte';
  import SadeEmpty from './SadeEmpty.svelte';
  import SadeRing from './SadeRing.svelte';

  let { ctx }: { ctx: IslandContext } = $props();
  const rings = $derived.by(() => {
    const load = ctx.system;
    if (!load) return [];
    const third = ctx.battery ? { name: 'Pil', value: ctx.battery.percent, low: ctx.battery.percent <= 20, color: 'var(--green)' } : load.gpu !== null ? { name: 'GPU', value: load.gpu, low: load.gpu >= 90, color: 'var(--working)' } : null;
    const ram = load.ramTotalGb > 0 ? (load.ramUsedGb / load.ramTotalGb) * 100 : 0;
    return [{ name: 'İşlemci', value: load.cpu, low: load.cpu >= 90, color: 'var(--blue)' }, { name: 'Bellek', value: ram, low: ram >= 90, color: '#8b7cff' }, ...(third ? [third] : [])];
  });
</script>

<div class="sd">
  {#if rings.length}
    <div class="panes">
      {#each rings as r (r.name)}
        <SadeRing ratio={r.value / 100} color={r.low ? 'var(--bad)' : r.color} value={percent(r.value)} name={r.name} title="Görev Yöneticisi'ni aç" onclick={openTaskManager} />
      {/each}
    </div>
  {:else}
    <SadeEmpty title="Ölçülüyor…" />
  {/if}
</div>
