<script lang="ts">
  // Müzik widget'ı: kapak kartı doldurur, üstünde başlık. Küçük ve büyük kartta düğmeler fare gelince ya da klavyeyle
  // belirir; orta kartta yazının altında hep durur. Konum çubuğu ve saniyelik güncelleme yok; olay yalnız parça/durum
  // değişince gelir. Kapak `http://zart.localhost` adresinden (ada ile aynı, CSP izinli).
  import Frame from '../Frame.svelte';
  import Glyph from '../Glyph.svelte';
  import Hero from '../Hero.svelte';
  import { musicControl, openPlayer, openTab, wd } from '../data.svelte';
  import { musicWidget } from '../model';

  const view = $derived(wd.musicOn ? musicWidget(wd.music) : null);
  const sub = $derived(view ? [view.artist || view.app, view.playing ? '' : 'duraklatıldı'].filter(Boolean).join(', ') : '');
</script>

<Frame id="music" bare tone={view && wd.artUrl ? 'lit' : ''}>
  {#if !wd.musicOn}
    <Hero full plain title="Müzik modülü kapalı" text="Ayarlar › Modüller'den aç." />
  {:else if !view}
    <Hero full plain title="Çalan bir şey yok" text="Müzik başlayınca burada görünür" />
  {:else}
    <button type="button" class="art" onclick={openPlayer} title="Çalan uygulamaya geç" aria-label="Çalan uygulamaya geç">
      {#if wd.artUrl}<img src={wd.artUrl} alt="" onerror={() => (wd.artUrl = null)} />{:else}<Glyph name="note" size={56} />{/if}
    </button>
    <div class="over">
      <button type="button" class="name hit" onclick={() => openTab('music')} title="Adada aç">
        <span class="say">{view.title}</span>
        <small class="cut">{sub || ' '}</small>
      </button>
      <div class="ctl">
        <button type="button" class="btn sq" disabled={!view.canPrev} onclick={() => musicControl('prev')} aria-label="Önceki"><Glyph name="prev" /></button>
        <button type="button" class="btn sq main" disabled={!view.canToggle} onclick={() => musicControl('toggle')} aria-label={view.playing ? 'Duraklat' : 'Oynat'}><Glyph name={view.playing ? 'pause' : 'play'} /></button>
        <button type="button" class="btn sq" disabled={!view.canNext} onclick={() => musicControl('next')} aria-label="Sonraki"><Glyph name="next" /></button>
      </div>
    </div>
  {/if}
</Frame>

<style>
  .art {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    color: var(--w-icon);
  }
  img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .over {
    position: relative;
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    pointer-events: none;
  }
  .over button {
    pointer-events: auto;
  }
  .name {
    display: block;
    max-width: 100%;
  }
  .say {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .name small {
    margin-top: 3px;
  }
  .ctl {
    display: flex;
    gap: 8px;
  }
  .btn.sq {
    width: 36px;
    height: 36px;
    border-radius: 50%;
  }
  /* Orta: kapak solda kare, yazı ve düğmeler sağda. */
  @container w (min-width: 260px) and (max-height: 249px) {
    .art {
      right: auto;
      width: 100cqh;
      background: var(--w-fill);
    }
    .over {
      margin-left: 100cqh;
      justify-content: space-between;
    }
    .say {
      font-size: 20px;
    }
  }
  /* Küçük, dar uzun ve büyük: kapak kartın tamamı, yazı altta, düğmeler ortada belirir. */
  @container w (max-width: 259px) or (min-height: 250px) {
    .art :global(svg) {
      margin-bottom: 40px;
    }
    .over {
      justify-content: flex-end;
      margin: -16px;
      padding: 16px;
    }
    /* Kapağın üstünde yazı: karartma her kapakta okutur. */
    :global(.widget.lit) .over {
      color: #fff;
      background: linear-gradient(transparent 30%, rgb(0 0 0 / 0.82));
    }
    :global(.widget.lit) small {
      color: rgb(255 255 255 / 0.88);
    }
    :global(.widget.lit) .btn:not(.main) {
      background: rgb(20 20 24 / 0.72);
    }
    .say {
      font-size: 16px;
      font-weight: 600;
    }
    .ctl {
      position: absolute;
      left: 0;
      right: 0;
      top: calc(50% - 32px);
      justify-content: center;
      opacity: 0;
      transform: translateY(6px);
      transition:
        opacity 160ms ease-out,
        transform 160ms ease-out;
    }
    :global(.widget.music:is(:hover, :focus-within)) .ctl {
      opacity: 1;
      transform: none;
    }
  }
  @container w (min-height: 250px) and (min-width: 260px) {
    .say {
      font-size: 28px;
      font-weight: 400;
    }
    .name small {
      font-size: 13px;
    }
    .ctl {
      gap: 14px;
      top: calc(50% - 40px);
    }
    .btn.sq {
      width: 52px;
      height: 52px;
    }
  }
  @media (hover: none) {
    .ctl {
      opacity: 1 !important;
      transform: none !important;
    }
  }
  :global([data-motion='off']) .ctl {
    transition: none;
  }
</style>
