<script lang="ts">
  // AI aracı limiti widget'ı: hesap başına 5 saatlik ve haftalık kalan hak, yenilenme ve bu hızla ne zaman biteceği.
  // Çubuktaki çizgi sürenin ne kadarının kaldığıdır: hak çizginin gerisindeyse hızlı harcanıyor. Veri adadaki limit
  // kartlarıyla aynı (`plan_accounts`, `limits://changed`); yeni okuma ya da istek yok.
  import Frame from '../Frame.svelte';
  import Hero from '../Hero.svelte';
  import { limitWidget, type LimitRow } from '../model';
  import { wd } from '../data.svelte';

  const view = $derived(limitWidget(wd.limits, wd.now));
</script>

{#snippet bar(row: LimitRow)}
  <div class="pace"><div class="track"><i class={row.tone} style:transform="scaleX({row.left / 100})"></i></div><u style:left="{row.pace * 100}%"></u></div>
{/snippet}

<Frame id="limit" title="Limit" meta={view ? 'yenilenmesine' : ''} open="ai">
  {#if !view}
    <Hero full plain title="Limit bilgisi yok" text="Ayarlar › Limit ve kullanım'dan Claude limit kartlarını aç." />
  {:else}
    <div class="cells">
      {#each view.rows as row (row.key)}
        <div class:tall={!view.small.includes(row)}>
          <span class="line"><b class="cut">{view.many ? row.account : row.span}<span class="tall">{view.many ? `, ${row.span.toLocaleLowerCase('tr')}` : ''}</span></b><b class="left {row.tone}">%{row.left}</b></span>
          {@render bar(row)}
          <small class="line"><span class="cut">{row.say}</span><span class="tall wide">{row.reset}</span></small>
        </div>
      {/each}
    </div>
    <div class="full">
      {#each view.rows as row (row.key)}
        <div class="line">
          <span class="cut who">{#if view.many}<b>{row.account}</b>{/if}<span class:only={!view.many}>{row.span}</span></span>
          {@render bar(row)}
          <b class="left {row.tone}">%{row.left}</b>
          <small class="when">{row.reset}</small>
        </div>
      {/each}
    </div>
    <small class="foot cut" class:hot={view.hot}>{view.foot}</small>
  {/if}
</Frame>

<style>
  .line {
    display: flex;
    align-items: center;
    gap: 12px;
    font-variant-numeric: tabular-nums;
  }
  .left {
    flex: none;
    margin-left: auto;
  }
  .left.warn {
    color: var(--w-wait);
  }
  .left.bad {
    color: var(--w-bad);
  }
  .pace {
    position: relative;
    flex: 1;
  }
  .pace u {
    position: absolute;
    top: -3px;
    bottom: -3px;
    width: 2px;
    margin-left: -1px;
    border-radius: 1px;
    background: var(--w-fg);
  }
  .cells,
  .full {
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    justify-content: space-evenly;
  }
  .cells .pace {
    margin: 6px 0 5px;
  }
  .who {
    flex: none;
    width: 96px;
    color: var(--w-dim);
  }
  .who b {
    margin-right: 5px;
  }
  .who b,
  .only {
    color: var(--w-fg);
  }
  .full .left {
    width: 40px;
    text-align: right;
  }
  .when {
    flex: none;
    width: 64px;
    text-align: right;
    white-space: nowrap;
  }
  .foot.hot {
    color: var(--w-fg);
  }
  .cells small {
    justify-content: space-between;
  }
  /* Orta: her pencere bir satır, altta en acil cümle. */
  @container w (max-width: 259px) or (min-height: 250px) {
    .full {
      display: none;
    }
  }
  @container w (max-width: 259px) {
    .foot {
      display: none;
    }
  }
  @container w (max-width: 259px) and (max-height: 165px) {
    .cells small {
      display: none;
    }
  }
  @container w (min-width: 260px) and (max-height: 249px) {
    .cells {
      display: none;
    }
  }
  @container w (min-width: 260px) and (max-height: 150px) {
    .foot {
      display: none;
    }
  }
  @container w (min-height: 250px) and (min-width: 260px) {
    .cells > div {
      font-size: 14px;
    }
    .track {
      height: 8px;
      border-radius: 4px;
    }
    .foot {
      font-size: 14px;
    }
  }
</style>
