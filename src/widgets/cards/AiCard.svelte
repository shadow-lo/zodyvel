<script lang="ts">
  // AI durumu widget'ı: iri Zody, seni en çok ilgilendiren oturum ve ne kadardır sürdüğü. Dokununca oturumun penceresi
  // öne gelir (onay bekliyorsa ada açılır). Limitler ayrı karttadır (LimitCard). Zody durağandır.
  import { characterOf } from '../../mascot/characters';
  import Face from '../Face.svelte';
  import Frame from '../Frame.svelte';
  import Hero from '../Hero.svelte';
  import { aiWidget, FILL_ROWS, type SessionRow } from '../model';
  import { openSession, openTab, wd } from '../data.svelte';

  const view = $derived(aiWidget(wd.agentsOn ? wd.agents : [], [], wd.now, FILL_ROWS));
  const first = $derived(view.rows[0]);
  const rest = $derived(view.rows.slice(1));
  const asks = $derived(first?.tone === 'wait');
  const go = (row: SessionRow) => (row.status === 'waiting_approval' && !wd.closedTabs.has('ai') ? openTab('ai') : void openSession(row.id));
  /** Satırın sağı: süren işte süre, bitende durum. */
  const tail = (row: SessionRow) => (row.tone === 'done' ? 'bitti' : row.tone === 'error' ? 'hata' : row.ago);
</script>

<Frame id="ai" bare>
  {#if !wd.agentsOn}
    <Hero full mood="sleep" title="AI modülü kapalı" text="Ayarlar › Yapay zekâ'dan aç." />
  {:else if !first}
    <Hero full mood="sleep" title="Zody uyuyor" text="Açık oturum yok" />
    {#if wd.askOn}<div class="btns wide long"><button type="button" class="btn" onclick={() => openTab('ask')}>Zody'ye yaz</button></div>{/if}
  {:else}
    <button type="button" class="whole" onclick={() => go(first)} aria-label="{first.project}: {first.say}" title="Penceresini öne getir"></button>
    <div class="face"><Face who={characterOf(first.tool)} mood={first.mood} size={100} /></div>
    <div class="side">
      <div class="lead"><b class="cut">{first.project}</b><small>{first.say}</small></div>
      {#if rest.length}
        <div class="rows">
          <ul>
            {#each rest as row (row.id)}
              <li>
                <button type="button" class="row hit" onclick={() => go(row)} title="Penceresini öne getir">
                  <Face who={characterOf(row.tool)} mood={row.mood} size={24} />
                  <span class="cut"><b>{row.project}</b><span class="tall">{row.text}</span></span>
                  <small>{tail(row)}</small>
                </button>
              </li>
            {/each}
          </ul>
        </div>
      {/if}
      <div class="ft btns">
        <button type="button" class="btn" class:main={asks} onclick={() => go(first)}>{first.status === 'waiting_approval' ? 'Onayı aç' : asks ? 'Cevapla' : 'Oturuma git'}</button>
        {#if wd.askOn}<button type="button" class="btn tall" onclick={() => openTab('ask')}>Zody'ye yaz</button>{/if}
      </div>
    </div>
  {/if}
</Frame>

<style>
  /* Zody'nin kutusu kareden 100 birimdir, çerçevesi 7-93 arası; boy kabın birimiyle ölçeklenir. */
  .face {
    position: absolute;
    pointer-events: none;
    width: var(--z);
    height: var(--z);
  }
  .face :global(:is(.zody, .ch)) {
    --s: var(--z) !important;
  }
  .side {
    pointer-events: none;
    display: flex;
    flex-direction: column;
    flex: 1 1 0;
    min-height: 0;
  }
  .side :is(button, .rows) {
    pointer-events: auto;
    position: relative;
  }
  .lead b {
    display: block;
    font-size: 15px;
  }
  .rows {
    --row: 25px;
    margin: 9px 0;
  }
  .row b {
    font-weight: 500;
  }
  .row .cut span {
    margin-left: 7px;
    color: var(--w-dim);
  }
  .row small {
    flex: none;
    font-variant-numeric: tabular-nums;
  }
  .btns {
    padding-top: 2px;
  }
  .btn {
    flex: 0 1 auto;
    padding: 0 18px;
  }
  /* Küçük: ad ve süre üstte, Zody alttan bakar. */
  @container w (max-width: 259px) and (max-height: 249px) {
    .face {
      --z: min(82cqw, 86cqh);
      left: 50%;
      top: 38cqh;
      margin-left: calc(var(--z) / -2);
    }
    .side > :not(.lead) {
      display: none;
    }
  }
  @container w (max-width: 259px) and (max-height: 135px) {
    .face {
      top: 48cqh;
    }
  }
  /* Orta: Zody sol alttan taşar. */
  @container w (min-width: 260px) and (max-height: 249px) {
    .face {
      --z: 104cqh;
      left: -18cqh;
      bottom: -30cqh;
    }
    .side {
      margin-left: calc(84cqh - 8px);
    }
  }
  /* Büyük ve dar uzun: Zody üstte ortada. */
  @container w (min-height: 250px) {
    .face {
      --z: min(44cqh, 78cqw);
      position: static;
      margin: -14px auto -16px;
    }
    .lead {
      text-align: center;
    }
    .lead b {
      font-size: 18px;
    }
    .lead small {
      font-size: 13px;
    }
    .rows {
      --row: 36px;
    }
    .btn {
      flex: 1;
      padding: 0 12px;
    }
  }
  @container w (min-height: 250px) and (max-width: 259px) {
    .row .cut span,
    .btns .tall {
      display: none;
    }
  }
</style>
