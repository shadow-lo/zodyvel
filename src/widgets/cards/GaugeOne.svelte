<script lang="ts">
  // Tek halkalık diziliş: büyük halka, altında adı ve değerleri; geniş kartta yazı yanda. Ayrı gösterge kartı ve tek
  // halkası kalan "Göstergeler" kartı aynısını kullanır.
  import type { Gauge } from '../gauges';
  import GaugeRing from './GaugeRing.svelte';

  let { g, press }: { g: Gauge; press: (g: Gauge) => void } = $props();
</script>

<button type="button" class="one" class:hot={g.hot} style:--c={g.color} aria-label={g.label} onclick={() => press(g)}>
  <GaugeRing {g} />
  <span class="tx">
    <b class="cut">{g.name}</b>
    <span class="num2">{g.value}</span>
    {#if g.temp && !g.middle}<span class="temp">{g.temp}</span>{/if}
    <small class="cut foot">{g.foot}</small>
  </span>
</button>

<style>
  .one {
    --d: clamp(36px, min(100cqw - 40px, 100cqh - 76px), 220px);
    --thick: 0.068;
    --icon: 0.38;
    flex: 1;
    min-height: 0;
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-evenly;
  }
  .tx {
    max-width: 100%;
    display: flex;
    align-items: baseline;
    justify-content: center;
    gap: 7px;
    white-space: nowrap;
    font-size: 12px;
    color: var(--w-dim);
    font-variant-numeric: tabular-nums;
  }
  .tx b {
    min-width: 0;
    font-size: 13px;
    color: var(--w-fg);
  }
  .foot {
    display: none;
  }
  .hot .temp {
    color: var(--red);
  }
  /* Orta boy: halka solda, yazılar yanında. */
  @container w (min-width: 260px) and (max-height: 249px) {
    .one {
      --d: clamp(36px, 100cqh - 48px, 160px);
      flex-direction: row;
      justify-content: flex-start;
      gap: 20px;
      padding-left: 8px;
    }
    .tx {
      flex: 1;
      min-width: 0;
      display: grid;
      grid-template-columns: auto 1fr;
      justify-content: start;
      gap: 2px 12px;
    }
    .tx b,
    .foot {
      grid-column: 1 / 3;
    }
    .foot {
      display: block;
    }
    .num2,
    .temp {
      font-size: 24px;
      font-weight: 600;
      line-height: 1.25;
      color: var(--w-fg);
    }
  }
</style>
