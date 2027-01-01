<script lang="ts">
  // Ayrı gösterge kartı: bir halka. Modülü kapalıysa ya da hesabı bilinmiyorsa nedenini yazar.
  import { gauge, ringOf, shut } from '../gauges';
  import { gaugeInput, pressGauge } from '../gauge-data.svelte';
  import Frame from '../Frame.svelte';
  import Hero from '../Hero.svelte';
  import type { GaugeWidget } from '../model';
  import GaugeOne from './GaugeOne.svelte';

  let { id }: { id: Exclude<GaugeWidget, 'gauges'> } = $props();
  const input = $derived(gaugeInput());
  const ring = $derived(ringOf(id)!);
  const why = $derived(shut(ring, input.modules));
  const g = $derived(why ? null : gauge(ring, input));
</script>

<Frame {id} bare tone="gauge">
  {#if why}
    <Hero full plain title={why.title} text="Ayarlar › Bilgisayar'dan aç." />
  {:else if g}
    <GaugeOne {g} press={pressGauge} />
  {:else}
    <Hero full plain title="İkinci Claude hesabı yok" text="Hesap kullanılınca burada görünür." />
  {/if}
</Frame>
