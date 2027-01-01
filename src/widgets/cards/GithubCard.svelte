<script lang="ts">
  // GitHub nöbeti widget'ı: Zody'nin nöbetinin zaten bildikleri dal çizgisinde; ana daldaki kırık CI ilk düğüm, ötekiler
  // yan dallar. Yeni ağ isteği yok: veri Rust'taki nöbet hafızasından (`widgets_nobet`) gelir ve nöbet bakınca
  // `nobet://widget` ile tazelenir. Zamanlayıcı ve animasyon yok.
  import { githubWidget } from '../extra';
  import Frame from '../Frame.svelte';
  import Hero from '../Hero.svelte';
  import { wd } from '../data.svelte';

  const view = $derived(githubWidget(wd.nobet));
  const n = $derived(view.rows.length);
</script>

<Frame id="github" bare>
  {#if !wd.nobet}
    <Hero full mood={wd.nobetMissed ? 'error' : 'idle'} title={wd.nobetMissed ? 'Okunamadı' : 'Yükleniyor…'} />
  {:else if !wd.nobet.on}
    <Hero full mood="sleep" title="GitHub nöbeti kapalı" text="Ayarlar › Zody'nin işleri'nden aç." />
  {:else if !n}
    <Hero full mood={wd.nobet.looked ? 'done' : 'idle'} title={wd.nobet.looked ? 'Her şey yolunda' : 'Henüz bakılmadı'} text={view.note} />
  {:else}
    <i class="trunk" aria-hidden="true"></i>
    <div class="rows">
      <ul>
        {#each view.rows as row (row.key)}
          <li class={row.tone} class:main={row.key === 'ci'} title={[row.text, row.sub].filter(Boolean).join(': ')}>
            <svg viewBox="0 0 48 48" preserveAspectRatio="xMinYMid slice" aria-hidden="true">
              {#if row.key === 'ci'}<circle cx="10" cy="24" r="10" /><path class="cross" d="M6.500 20.500l7 7m0-7l-7 7" />
              {:else}<path class="twig" d="M10 0C10 14 16 24 30 24" /><circle cx="31" cy="24" r="6.500" />{/if}
            </svg>
            <span class="tx">
              <b class="cut full">{row.text}</b><small class="cut full">{row.sub ?? ''}</small>
              <b class="cut short">{row.short}</b><small class="cut short">{row.tail}</small>
            </span>
          </li>
        {/each}
      </ul>
    </div>
    <small class="tall note">{view.note}</small>
  {/if}
</Frame>

<style>
  .trunk {
    position: absolute;
    left: 24px;
    top: 0;
    bottom: 0;
    width: 4px;
    background: var(--w-fill);
  }
  .rows {
    --row: 36px;
    position: relative;
  }
  li {
    --c: var(--w-ok);
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .warn {
    --c: var(--w-wait);
  }
  .bad {
    --c: var(--w-bad);
  }
  svg {
    flex: none;
    width: 48px;
    height: var(--row);
    fill: var(--c);
  }
  .twig {
    fill: none;
    stroke: var(--c);
    stroke-width: 4;
  }
  .cross {
    stroke: var(--w-knot);
    stroke-width: 2.6;
    stroke-linecap: round;
  }
  .main svg {
    margin-right: -18px;
  }
  .tx {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .full:is(b) {
    flex: none;
    max-width: 100%;
    font-weight: 500;
  }
  small.full {
    flex: 1;
    text-align: right;
  }
  .main b {
    font-weight: 600;
    font-size: 16px;
  }
  .short {
    display: none;
  }
  .note {
    margin-left: 34px;
  }
  /* Küçük: her konu iki kısa satır. */
  @container w (max-width: 259px) {
    .rows {
      --row: 48px;
    }
    .main b {
      font-size: 14px;
    }
    .tx {
      display: block;
    }
    .full {
      display: none;
    }
    .short {
      display: block;
    }
  }
  @container w (max-width: 259px) and (max-height: 165px) {
    .rows {
      --row: 40px;
    }
  }
  @container w (min-height: 250px) {
    .rows {
      --row: 52px;
    }
  }
  @container w (min-height: 250px) and (min-width: 260px) {
    li {
      font-size: 15px;
    }
    .main b {
      font-size: 19px;
    }
  }
</style>
