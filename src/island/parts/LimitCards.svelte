<script lang="ts">
  // Z7: iki AI aracı hesabının limit kartları (her zaman iki kart). Her kartta 5 saatlik ve haftalık kalan yüzde,
  // ince çubuk (scaleX) ve yenilenme. Veri yoksa ya da eskiyse uydurma sayı yok: "son bilinen · 2 sa önce" ya da
  // "veri yok" ve sohbet sitesi kullanım sayfasını tarayıcıda açan düğme. Animasyon yok; dakika tikinde yeniden
  // hesaplanır (yeni zamanlayıcı yok).
  import { cardView } from '../../lib/limits';
  import { call } from '../../lib/ipc';
  import { data } from '../../lib/store.svelte';

  /** `slim` (Sekmeler teması, AI oturum listesinin altı): hesap başına tek satır; iki pencereden az kalanı, ayrıntı ipucunda. */
  let { row = false, slim = false }: { row?: boolean; slim?: boolean } = $props();

  const cards = $derived.by(() => {
    void data.minute;
    return data.limits.map(a => cardView(a, Date.now()));
  });

  function openUsage() {
    void call('plan_usage_open');
  }
</script>

{#if cards.length && slim}
  <div class="cards">
    {#each cards as c (c.slot)}
      {@const w = [c.five, c.week].reduce((m, x) => (!m || (x && x.left < m.left) ? x : m), null)}
      {#if w && c.state === 'live'}
        <div class="w slim {w.tone}" title={[c.five, c.week].flatMap(x => (x ? [`${x.title}\n${x.reset}`] : [])).join('\n')}>
          <span class="nm">{c.title}</span>
          <span class="bar"><i style:transform="scaleX({w.left / 100})"></i></span>
          <span class="p">%{w.left}</span>
        </div>
      {:else}
        <button class="w slim old" onclick={openUsage} title={`${w ? `Son bilinen: %${w.left} kaldı (${c.ago})` : 'Veri yok'}\nclaude.ai kullanım sayfasını tarayıcıda açar`}>
          <span class="nm">{c.title}</span>
          <span class="ago">{w ? `%${w.left} · ${c.ago}` : 'veri yok'}</span>
        </button>
      {/if}
    {/each}
  </div>
{:else if cards.length}
  <div class="cards" class:row>
    {#each cards as c (c.slot)}
      <section class="card" class:dim={c.state !== 'live'} aria-label="{c.title} Claude limiti">
        <header>
          <b title={c.title}>{c.title}</b>
          <small title={c.state === 'stale' ? 'Son bilinen değer: o hesapta bir süredir Claude Code çalışmadı' : ''}>{c.state === 'stale' ? c.ago : c.state === 'empty' ? 'veri yok' : c.source}</small>
        </header>
        {#if c.state === 'empty'}
          <button class="open" onclick={openUsage} title="claude.ai kullanım sayfasını tarayıcıda açar">Kullanımı aç</button>
        {:else}
          {#each [['5 sa', c.five], ['Hafta', c.week]] as const as [name, w], i (i)}
            {#if w}
              <div class="w {w.tone}" title={`${w.title}\n${w.reset}`}>
                <span class="n">{name}</span>
                <span class="bar"><i style:transform="scaleX({w.left / 100})"></i></span>
                <span class="p">%{w.left}</span>
              </div>
            {/if}
          {/each}
          {#if c.state === 'stale'}
            <button class="open" onclick={openUsage} title="claude.ai kullanım sayfasını tarayıcıda açar">Kullanımı aç</button>
          {:else if c.five}
            <small class="reset">{c.five.reset}</small>
          {/if}
        {/if}
      </section>
    {/each}
  </div>
{/if}

<style>
  .cards {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .cards.row {
    flex-direction: row;
  }
  .row .card {
    flex: 1;
  }
  .card {
    background: var(--surface-2);
    border-radius: 10px;
    padding: 6px 8px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }
  header {
    display: flex;
    align-items: baseline;
    gap: 6px;
    min-width: 0;
  }
  header b {
    font-size: var(--fs-11);
    font-weight: 650;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  header small {
    margin-left: auto;
    font-size: var(--fs-10);
    color: var(--text-3);
    white-space: nowrap;
  }
  .w {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--fs-10);
    font-variant-numeric: tabular-nums;
    color: var(--text-2);
  }
  .slim {
    padding: 0 6px;
    min-height: 16px;
    font-size: var(--fs-11);
    text-align: left;
  }
  .nm {
    flex: 0 1 auto;
    min-width: 0;
    max-width: 62px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ago {
    margin-left: auto;
    color: var(--text-3);
    white-space: nowrap;
  }
  .old:hover .ago {
    color: var(--text);
  }
  .n {
    min-width: 30px;
    max-width: 52px;
    flex: none;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bar {
    flex: 1;
    height: 4px;
    border-radius: 2px;
    background: var(--wa-8);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--text-2);
    transform-origin: left;
  }
  .w.warn .bar i {
    background: var(--amber);
  }
  .w.bad .bar i {
    background: var(--red);
  }
  .w.bad .p {
    color: var(--text);
  }
  .p {
    width: 30px;
    text-align: right;
    flex: none;
  }
  .dim .w {
    opacity: 0.6;
  }
  .reset {
    font-size: var(--fs-10);
    color: var(--text-3);
  }
  .open {
    align-self: flex-start;
    font-size: var(--fs-10);
    color: var(--text-2);
    padding: 1px 0;
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .open:hover {
    color: var(--text);
  }
</style>
