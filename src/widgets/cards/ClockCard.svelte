<script lang="ts">
  // Saat widget'ı: kadranın dış halkasında önümüzdeki 12 saatin planları; genişse yanında, yüksekse altında rakam, tarih
  // ve sıradaki iş. Saniye yok, dakikada bir tazelenir. Sıradaki iş Karşılama kartıyla aynı kuraldan gelir.
  import Frame from '../Frame.svelte';
  import { clockWidget, planArcs } from '../model';
  import { toTab, wd } from '../data.svelte';

  const events = $derived(wd.todayOn ? (wd.today?.events ?? null) : null);
  const view = $derived(clockWidget(wd.now, events, wd.todosOn ? (wd.today?.todos ?? null) : null));
  const arcs = $derived(planArcs(wd.now, events ?? []));
  const at = $derived(new Date(wd.now));
  const minute = $derived(at.getMinutes() * 6);
  const hour = $derived((at.getHours() % 12) * 30 + at.getMinutes() / 2);
  /** Halkanın çevresi (yarıçap 93). */
  const RING = 2 * Math.PI * 93;
</script>

<Frame id="clock" bare>
  <button type="button" class="dial hit" {...toTab('agenda')} aria-label={wd.closedTabs.has('agenda') ? `Saat ${view.time}` : `Saat ${view.time}. Ajandayı aç`} title={view.next ? `${view.next.title}, ${view.next.foot || view.next.sub}` : wd.closedTabs.has('agenda') ? undefined : 'Ajandayı aç'}>
    <svg viewBox="0 0 200 200" aria-hidden="true">
      <circle class="ring" cx="100" cy="100" r="93" />
      {#each arcs as arc, i (arc.key)}
        <circle class="ring plan" class:later={i > 0} cx="100" cy="100" r="93" stroke-dasharray="{((arc.to - arc.from) / 360) * RING} {RING}" transform="rotate({arc.from - 90} 100 100)" />
      {/each}
      {#each { length: 12 } as _, i (i)}
        <rect x="98.3" y={i % 3 ? 20 : 19} width="3.4" height={i % 3 ? 7 : 14} rx="1.7" opacity={i % 3 ? 0.4 : 0.9} transform="rotate({i * 30} 100 100)" />
      {/each}
      <rect x="95.5" y="54" width="9" height="52" rx="4.5" transform="rotate({hour} 100 100)" />
      <rect x="97" y="31" width="6" height="75" rx="3" transform="rotate({minute} 100 100)" />
      <circle class="pin" cx="100" cy="100" r="7.5" />
    </svg>
  </button>
  <div class="info">
    <div class="now">
      <div class="num">{view.time}</div>
      <small class="cut">{view.date}</small>
    </div>
    {#if view.next}
      <button type="button" class="next hit" {...toTab(view.next.go === 'todos' ? 'todos' : 'agenda')}>
        <b class="cut">{view.next.title}</b><small class="cut">{view.next.foot || view.next.sub}</small>
      </button>
    {:else if wd.today && (wd.todayOn || wd.todosOn)}
      <small class="next">Bugün başka plan yok</small>
    {/if}
  </div>
</Frame>

<style>
  .dial {
    flex: 1 1 0;
    min-height: 0;
    margin: -6px;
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
  .ring {
    fill: none;
    stroke: var(--w-fill);
    stroke-width: 9;
  }
  .plan {
    stroke: var(--w-main);
  }
  .later {
    stroke-opacity: 0.5;
  }
  .pin {
    fill: var(--w-main);
  }
  .info {
    display: none;
  }
  .num {
    font-size: 46px;
  }
  .now small {
    margin-top: 5px;
    font-size: 13px;
  }
  .next {
    display: block;
    max-width: 100%;
  }
  .next b {
    display: block;
  }
  /* Orta: solda kadran, sağda rakam ve sıradaki. */
  @container w (min-width: 260px) and (max-height: 249px) {
    .dial {
      position: absolute;
      left: 16px;
      top: 16px;
      width: calc(100cqh - 20px);
      height: calc(100cqh - 20px);
    }
    .info {
      flex: 1 1 0;
      min-height: 0;
      margin-left: calc(100cqh - 10px);
      display: flex;
      flex-direction: column;
    }
    .next {
      margin-top: auto;
    }
  }
  @container w (min-width: 260px) and (max-height: 130px) {
    .num {
      font-size: 34px;
    }
  }
  /* Büyük: kadran üstte, altta iki uçta rakam ve sıradaki. */
  @container w (min-height: 250px) {
    .dial {
      margin: -2px -2px 6px;
    }
    .info {
      display: flex;
      align-items: flex-end;
      justify-content: space-between;
      gap: 16px;
    }
    .info > * {
      min-width: 0;
    }
    .num {
      font-size: 36px;
    }
    .now small {
      font-size: 12px;
    }
    .now {
      flex: none;
    }
    .next {
      text-align: right;
    }
  }
  @container w (min-height: 250px) and (max-width: 259px) {
    .info {
      flex-direction: column;
      align-items: stretch;
      gap: 14px;
    }
    .next {
      text-align: left;
    }
    .num {
      font-size: 44px;
    }
  }
</style>
