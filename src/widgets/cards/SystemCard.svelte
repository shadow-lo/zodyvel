<script lang="ts">
  // Sistem widget'ı: CPU, RAM ve ekran kartının son iki dakikası. Ölçümü Rust yalnız bu pencere görünürken yapar
  // (`watchSystem`, iki saniyede bir); burada zamanlayıcı yok, gelen değerler yalnız kart dururken bellekte tutulur.
  import { untrack } from 'svelte';
  import Frame from '../Frame.svelte';
  import Hero from '../Hero.svelte';
  import { pushHistory, sparkPath, systemWidget } from '../model';
  import { wd } from '../data.svelte';

  const rows = $derived(wd.systemOn ? systemWidget(wd.load) : null);
  /** Derece veren bir parça varsa sütunu çizilir; yoksa yeri grafiğe kalır. */
  const warm = $derived(!!rows?.some(r => r.temp));
  let past = $state.raw<Record<string, number[]>>({});
  // Pencere gizlenince değer silinir: arada boşluk kalmasın diye grafik de baştan başlar.
  $effect(() => {
    const list = rows;
    untrack(() => (past = list ? pushHistory(past, list) : {}));
  });
</script>

<Frame id="system" meta={rows ? 'son 2 dk' : ''} open="pc">
  {#if !wd.systemOn}
    <Hero full plain title="Sistem modülü kapalı" text="Ayarlar › Bilgisayar'dan aç." />
  {:else if !rows}
    <Hero full plain title="Ölçülüyor…" text="İlk değer birazdan gelir" />
  {:else}
    <div class="vals">
      {#each rows as row (row.key)}
        {@const line = sparkPath(past[row.key] ?? [row.pct])}
        <div class="line {row.key}" class:hot={row.hot}>
          <span class="name"><b>{row.label}</b>{#if row.sub}<small class="cut wide" title={row.sub}>{row.sub}</small>{/if}</span>
          <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true"><path class="under" d="{line}V100H{line.slice(1, line.indexOf(' '))}z" /><path class="top" d={line} /></svg>
          <span class="nums">
            <span class="val"><b>{row.value}</b><small class="tall wide">en çok %{Math.max(...(past[row.key] ?? [row.pct]))}</small></span>
            {#if warm}<span class="temp" class:heated={row.heated}>{row.temp}</span>{/if}
          </span>
        </div>
      {/each}
    </div>
  {/if}
</Frame>

<style>
  .vals {
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .line {
    --c: var(--w-main);
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    line-height: 1.2;
    font-variant-numeric: tabular-nums;
  }
  .ram {
    --c: var(--w-second);
  }
  .gpu0,
  .gpu1 {
    --c: var(--w-third);
  }
  .hot {
    --c: var(--w-bad);
  }
  .hot .val b {
    color: var(--w-bad);
  }
  .name b {
    white-space: nowrap;
  }
  .name {
    flex: none;
    width: 34px;
  }
  .nums {
    flex: none;
    text-align: right;
  }
  .temp {
    display: block;
    font-size: 12px;
    color: var(--w-dim);
  }
  .temp.heated {
    color: var(--w-bad);
  }
  svg {
    flex: 1;
    width: 0;
    height: 100%;
    max-height: 90px;
  }
  .top {
    fill: none;
    stroke: var(--c);
    stroke-width: 1.8;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
  }
  .under {
    fill: var(--c);
    opacity: 0.18;
  }
  @container w (max-width: 259px) {
    .val {
      width: 34px;
    }
  }
  @container w (max-height: 165px) {
    .vals {
      gap: 4px;
    }
    .name small {
      display: none;
    }
  }
  @container w (min-width: 260px) {
    .nums {
      display: flex;
      align-items: baseline;
    }
    .temp {
      width: 34px;
      font-size: 14px;
    }
    .name {
      width: 104px;
    }
    .val {
      width: 42px;
    }
    .val b {
      font-size: 15px;
    }
  }
  /* Büyük: ad ve değer üstte, grafik altında boydan boya. */
  @container w (min-width: 260px) and (min-height: 250px) {
    .vals {
      gap: 14px;
    }
    .line {
      display: grid;
      grid-template: auto minmax(0, 1fr) / minmax(0, 1fr) auto;
      gap: 5px 12px;
      align-items: baseline;
    }
    .name,
    .val {
      width: auto;
      display: flex;
      align-items: baseline;
      gap: 8px;
      min-width: 0;
    }
    .val {
      flex-direction: row-reverse;
    }
    .val b {
      font-size: 17px;
    }
    svg {
      grid-area: 2 / 1 / 3 / 3;
      width: 100%;
      max-height: none;
    }
  }
</style>
