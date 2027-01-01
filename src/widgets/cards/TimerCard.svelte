<script lang="ts">
  // Pomodoro / sayaç widget'ı: Zodymetre'nin (Bugün) görünümü. Kalan süre kadranda dolu dilimdir; tam tur bir saat. Sayım Rust'ta işler ve bitince Zody sesi/bildirimi
  // oradan gelir; bu kart yalnız gösterir. Saniye tikini yalnız bir Zodymetre ÇALIŞIRKEN kurar (boşta zamanlayıcı yok).
  import Frame from '../Frame.svelte';
  import Glyph from '../Glyph.svelte';
  import Hero from '../Hero.svelte';
  import { timerSweep, timerWidget } from '../model';
  import { toTab, todayOp, wd } from '../data.svelte';

  let tick = $state(Date.now());
  const view = $derived(wd.timerOn ? timerWidget(wd.today?.meters ?? [], tick) : null);
  const running = $derived(view?.running ?? false);
  const label = $derived(view ? (view.finished ? 'Bitti' : view.label) : '25:00');
  const sweep = $derived(view ? timerSweep(view.leftMs, view.minutes) : 150);
  /** Dilim: 12 yönünden saat yönünde. */
  const slice = $derived.by(() => {
    const t = ((sweep - 90) * Math.PI) / 180;
    return `M100 100V22A78 78 0 ${sweep > 180 ? 1 : 0} 1 ${(100 + 78 * Math.cos(t)).toFixed(2)} ${(100 + 78 * Math.sin(t)).toFixed(2)}z`;
  });
  const about = $derived(view ? view.rounds ? `Bugün ${view.rounds} tur` : `${view.minutes} dakikalık` : '25 dakikalık');

  /** Hiç Zodymetre yokken: 25 dakikalık bir tane kurar ve başlatır. */
  async function quick() {
    if (await todayOp({ op: 'meterAdd', name: 'Odak', minutes: 25, color: '#ff8a3d', sound: true })) {
      await todayOp({ op: 'timerStart', id: wd.today?.meters.at(-1)?.id });
    }
  }

  $effect(() => {
    if (!running) return;
    tick = Date.now();
    const timer = setInterval(() => (tick = Date.now()), 1000);
    return () => clearInterval(timer);
  });
</script>

{#snippet toggle()}
  {#if view}
    <button type="button" class="btn sq main" onclick={() => todayOp({ op: running ? 'timerPause' : 'timerStart', id: view.id })} aria-label={running ? 'Duraklat' : view.finished ? 'Yeniden başlat' : 'Başlat'}><Glyph name={running ? 'pause' : 'play'} size={15} /></button>
  {:else}
    <button type="button" class="btn sq main" onclick={quick} aria-label="25 dakika odaklan" title="25 dakika odaklan"><Glyph name="play" size={15} /></button>
  {/if}
{/snippet}

<Frame id="timer" bare>
  {#if !wd.timerOn}
    <Hero full mood="sleep" title="Zodymetre modülü kapalı" text="Ayarlar › Günlük'ten aç." />
  {:else if !wd.today}
    <Hero full mood={wd.todayMissed ? 'error' : 'idle'} title={wd.todayMissed ? 'Okunamadı' : 'Yükleniyor…'} />
  {:else}
    <button type="button" class="dial hit" {...toTab('meters')} aria-label={wd.closedTabs.has('meters') ? `${view?.name ?? 'Odak'}: ${label}` : `${view?.name ?? 'Odak'}: ${label}. Adada aç`}>
      <svg viewBox="0 0 200 200" aria-hidden="true">
        {#each { length: 60 } as _, i (i)}
          <rect x="99" y="4" width="2" height={i % 5 ? 6 : 11} rx="1" opacity={i % 5 ? 0.35 : 0.85} transform="rotate({i * 6} 100 100)" />
        {/each}
        <circle class="rail" cx="100" cy="100" r="78" />
        {#if sweep >= 359.9}<circle class="left" cx="100" cy="100" r="78" />{:else if sweep > 0}<path class="left" d={slice} />{/if}
        <circle cx="100" cy="100" r="9" />
      </svg>
    </button>
    <div class="info">
      <div class="time"><div class="num">{label}</div><small class="cut">{view?.name ?? 'Odak'}<span class="about">, {about.toLocaleLowerCase('tr')}</span></small></div>
      <div class="acts">
        {@render toggle()}
        {#if view}
          <button type="button" class="btn sq more" onclick={() => todayOp({ op: 'timerAdd', id: view.id, minutes: 5 })} aria-label="5 dakika ekle">+5</button>
          <button type="button" class="btn sq more" onclick={() => todayOp({ op: 'timerReset', id: view.id })} aria-label="Sıfırla" title="Sıfırla"><Glyph name="reset" /></button>
        {/if}
      </div>
    </div>
  {/if}
</Frame>

<style>
  .dial {
    flex: 1 1 0;
    min-height: 0;
    margin: -8px -8px 0;
    display: grid;
    place-items: center;
  }
  svg {
    display: block;
    width: 100%;
    height: 100%;
    min-height: 0;
    fill: var(--w-fg);
  }
  .rail {
    fill: var(--w-fill);
  }
  /* Saniyede bir küçük adım: geçiş yok, sayaç işlerken sürekli çizim olmasın. */
  .left {
    fill: var(--w-main);
  }
  .info {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .time {
    flex: 1;
    min-width: 0;
  }
  .acts {
    flex: none;
    display: flex;
    gap: 8px;
  }
  .btn.sq {
    width: 36px;
    height: 36px;
    border-radius: 50%;
  }
  /* Küçük: kadran, altında süre ve başlat. */
  @container w (max-width: 259px) {
    .num {
      font-size: 19px;
      letter-spacing: 0;
    }
    .more,
    .about {
      display: none;
    }
    .btn.sq {
      width: 32px;
      height: 32px;
    }
  }
  @container w (max-width: 259px) and (max-height: 249px) {
    .time small {
      display: none;
    }
  }
  /* Orta: solda kadran. */
  @container w (min-width: 260px) and (max-height: 249px) {
    .dial {
      position: absolute;
      left: 14px;
      top: 12px;
      margin: 0;
      width: calc(100cqh - 24px);
      height: calc(100cqh - 24px);
    }
    .info {
      flex: 1 1 0;
      min-height: 0;
      margin-left: calc(100cqh - 8px);
      flex-direction: column;
      align-items: stretch;
      justify-content: space-between;
    }
    .time {
      flex: none;
    }
    .num {
      font-size: 46px;
    }
    .time small {
      margin-top: 5px;
      font-size: 13px;
    }
  }
  @container w (min-width: 260px) and (max-height: 135px) {
    .num {
      font-size: 32px;
    }
    .time small {
      margin-top: 2px;
    }
  }
  @container w (min-height: 250px) and (max-width: 259px) {
    .info {
      flex-direction: column;
      align-items: stretch;
    }
    .num {
      font-size: 40px;
      letter-spacing: -0.02em;
    }
    .more {
      display: flex;
    }
    .btn.sq {
      width: 36px;
      height: 36px;
    }
  }
  @container w (min-height: 250px) and (min-width: 260px) {
    .dial {
      margin-bottom: 6px;
    }
    .num {
      font-size: 42px;
    }
    .time small {
      margin-top: 5px;
      font-size: 13px;
    }
    .btn.sq {
      width: 42px;
      height: 42px;
    }
  }
</style>
