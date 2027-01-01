<script lang="ts">
  // "Göstergeler": seçilen halkalar tek kartta. Orta boyda yan yana, küçükte satır ya da 2×2, büyükte ayrıntılı satırlar.
  // Düzenlerken kartta halkaların yerine seçenekleri durur.
  import { choices, gauge, GAUGE_FACES, shownGauges, toggled } from '../gauges';
  import { gaugeInput, pressGauge, saveGauges } from '../gauge-data.svelte';
  import Frame from '../Frame.svelte';
  import Hero from '../Hero.svelte';
  import GaugeOne from './GaugeOne.svelte';
  import GaugeRing from './GaugeRing.svelte';

  let { editing = false }: { editing?: boolean } = $props();
  const input = $derived(gaugeInput());
  const list = $derived(shownGauges(input).map(id => gauge(id, input)!));
  /** Derecesi ayrı yazılacak halka var; yoksa büyük kartta sütunu da yok. */
  const warm = $derived(list.some(g => g.temp && !g.middle));
  const picks = $derived(editing ? choices(input) : []);

  /** Seçenekler kartın sürüklenmesini başlatmaz. */
  const keep = (e: PointerEvent) => e.stopPropagation();
  function pick(id: (typeof picks)[number]['id']): void {
    const rings = toggled(id, input);
    if (rings) saveGauges({ rings });
  }
</script>

<Frame id="gauges" bare tone="gauge">
  {#if editing}
    <div class="pick">
      <div class="faces" role="radiogroup" aria-label="Göstergelerin ortası">
        {#each GAUGE_FACES as [id, name] (id)}<button type="button" role="radio" aria-checked={input.prefs.face === id} onpointerdown={keep} onclick={() => saveGauges({ face: id })}>{name}</button>{/each}
      </div>
      <div class="chips" role="group" aria-label="Görünen halkalar">
        {#each picks as c (c.id)}
          <button type="button" style:--c={c.color} aria-pressed={c.on} disabled={!!c.why} title={c.why?.title ?? c.name} onpointerdown={keep} onclick={() => pick(c.id)}>
            <i></i><span class="cut">{c.name}{#if c.why || c.sub}<small class="cut">{c.why?.short ?? c.sub}</small>{/if}</span>
          </button>
        {/each}
      </div>
    </div>
  {:else if !list.length}
    <Hero full plain title="Göstergeler kapalı" text="Ayarlar › Bilgisayar'dan aç." />
  {:else if list.length === 1}
    <GaugeOne g={list[0]!} press={pressGauge} />
  {:else}
    <div class="all n{list.length}">
      {#each list as g (g.id)}
        <button type="button" class="cell" class:hot={g.hot} style:--c={g.color} aria-label={g.label} title={g.name} onclick={() => pressGauge(g)}>
          <GaugeRing {g} />
          <span class="name"><b class="cut">{g.name}</b><small class="cut">{g.foot}</small></span>
          <span class="value">{g.value}</span>
          <span class="side" class:temp={!!g.temp && !g.middle}>{g.side}</span>
          {#if warm}<span class="own" class:temp={!!g.temp}>{g.middle ? '' : g.temp}</span>{/if}
        </button>
      {/each}
    </div>
  {/if}
</Frame>

<style>
  .all {
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    font-variant-numeric: tabular-nums;
  }
  .cell {
    min-width: 0;
    line-height: 1.2;
  }
  .value {
    font-weight: 600;
  }
  .side,
  .own {
    color: var(--w-dim);
    white-space: nowrap;
  }
  .hot :is(.temp, .name small) {
    color: var(--red);
  }

  /* Orta: yan yana, altında yüzde ve derece. */
  .all {
    justify-content: space-around;
    align-items: center;
    --d: min(84px, 100cqh - 72px);
  }
  .n4 {
    --d: min(70px, 100cqh - 72px);
  }
  .n5 {
    --d: min(56px, 100cqh - 72px);
  }
  .n6 {
    --d: min(46px, 100cqh - 72px);
  }
  .cell {
    display: grid;
    justify-items: center;
    gap: 1px;
  }
  .cell > :global(.gauge-ring) {
    margin-bottom: 6px;
  }
  .name,
  .own {
    display: none;
  }
  .value {
    min-height: 18px;
    font-size: 14px;
    line-height: 18px;
  }
  .side {
    font-size: 12px;
    line-height: 16px;
  }

  /* Küçük: iki ya da üç satır. */
  @container w (max-width: 259px) {
    .all {
      --d: min(42px, 100cqw - 90px);
      flex-direction: column;
      align-items: stretch;
    }
    .cell {
      display: flex;
      align-items: center;
      gap: 10px;
    }
    .cell > :global(.gauge-ring) {
      margin: 0;
    }
    .value {
      font-size: 17px;
    }
    .side {
      font-size: 13px;
      overflow: hidden;
      text-overflow: ellipsis;
    }
  }
  /* Küçük ve alçak: dört halka 2×2; fazlası sığmaz. */
  @container w (max-width: 259px) and (max-height: 249px) {
    .all:is(.n4, .n5, .n6) {
      --d: min(46px, 50cqh - 38px);
      display: grid;
      grid-template-columns: 1fr 1fr;
      align-content: space-around;
    }
    .all:is(.n4, .n5, .n6) .cell {
      display: grid;
      grid-template-columns: auto auto;
      justify-content: center;
      gap: 2px 5px;
    }
    .all:is(.n4, .n5, .n6) .cell > :global(.gauge-ring) {
      grid-column: 1 / 3;
      justify-self: center;
    }
    .cell:nth-child(n + 5) {
      display: none !important;
    }
    .all:is(.n4, .n5, .n6) .value {
      min-height: 15px;
      font-size: 12.5px;
      line-height: 15px;
    }
    .all:is(.n4, .n5, .n6) .value:not(:has(+ .side.temp)) {
      grid-column: 1 / 3;
    }
    .all:is(.n4, .n5, .n6) .side {
      font-size: 12px;
      line-height: 15px;
    }
    .all:is(.n4, .n5, .n6) .side:not(.temp) {
      display: none;
    }
  }
  /* Büyük: ad, ayrıntı, yüzde ve derece. */
  @container w (min-width: 260px) and (min-height: 250px) {
    .all {
      --d: min(46px, (100cqh - 32px) / 6 - 4px);
      flex-direction: column;
      align-items: stretch;
    }
    .cell {
      display: flex;
      align-items: center;
      gap: 13px;
    }
    .cell > :global(.gauge-ring) {
      margin: 0;
    }
    .name {
      flex: 1;
      min-width: 0;
      display: grid;
    }
    .name b {
      font-size: 13.5px;
    }
    .value {
      font-size: 18px;
    }
    .side {
      display: none;
    }
    .own {
      display: block;
      width: 40px;
      text-align: right;
      font-size: 15px;
      color: var(--w-fg);
    }
  }

  /* Seçme: düzenleme araçları köşelerde ve altta durur (EditTools), seçenekler aralarında. */
  .pick {
    position: absolute;
    inset: 8px 10px 44px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }
  .pick button {
    pointer-events: auto;
  }
  .faces {
    flex: none;
    display: flex;
    padding: 2px;
    border-radius: 13px;
    background: var(--w-fill);
  }
  .faces button {
    height: 22px;
    padding: 0 8px;
    border-radius: 11px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--w-dim);
  }
  .faces button[aria-checked='true'] {
    background: var(--w-main);
    color: var(--w-on);
  }
  .chips {
    flex: 1;
    min-height: 0;
    width: 100%;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    grid-auto-rows: minmax(0, 40px);
    align-content: center;
    gap: 4px;
  }
  .chips button {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 7px;
    border-radius: 12px;
    background: rgb(255 255 255 / 0.05);
    font-size: 11.5px;
    font-weight: 600;
    line-height: 1.15;
    color: var(--w-dim);
  }
  .chips i {
    flex: none;
    width: 11px;
    height: 11px;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1.5px rgb(255 255 255 / 0.28);
  }
  .chips button[aria-pressed='true'] {
    background: var(--w-fill);
    color: var(--w-fg);
  }
  .chips button[aria-pressed='true'] i {
    background: var(--c);
    box-shadow: none;
  }
  .chips button:disabled {
    cursor: default;
    opacity: 0.5;
  }
  .chips small {
    font-size: 10.5px;
    font-weight: 500;
  }
  @container w (max-width: 259px) {
    .chips span {
      white-space: normal;
    }
  }
  @container w (min-width: 260px) {
    .chips {
      gap: 6px;
    }
    .chips button {
      gap: 9px;
      padding: 0 10px;
      font-size: 12.5px;
    }
    .chips i {
      width: 14px;
      height: 14px;
    }
  }
  @container w (min-width: 260px) and (max-height: 249px) {
    .chips {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }
</style>
