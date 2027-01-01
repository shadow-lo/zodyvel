<script lang="ts">
  // Dock'un açılır paneli (D2.5): takvim, ses, güç, widget panelleri, widget ayarı, gizli tepsi simgeleri ve sağ tık menüsü. Tek pencere,
  // içerik `kind`'a göre. Dışına tıklayınca (odak kaybı) Rust kapatır; Esc de kapatır. Ortak store.svelte.ts içe
  // alınmaz: bu pencerenin izinleri yalnız burada geçen komutlarla sınırlı kalsın.
  //
  // Hareket (eskiz): panel tıklanan düğmenin üstünden yaylanarak büyür, içindeki bölümler sırayla belirir; kapanırken
  // kısa bir inişle kaybolur. Yalnız transform ve opacity.
  import { widgetOn } from '../../lib/parts';
  import { onMount, tick } from 'svelte';
  import { call, inTauri, on } from '../../lib/ipc';
  import { motionLevel, osReducedMotion, type MotionLevel } from '../../lib/motion';
  import type { Settings } from '../../lib/types';
  import { LEAVE, play, SPRING } from '../flip';
  import { panelLook } from '../panel-look.svelte';
  import Calendar, { warm } from './Calendar.svelte';
  import Menu from './Menu.svelte';
  import Power from './Power.svelte';
  import Tiles from './Tiles.svelte';
  import Volume from './Volume.svelte';
  import Tray from './Tray.svelte';
  import WidgetPanel from './WidgetPanel.svelte';
  import { panelTile } from '../panel-kind';
  import { fit, FOOT } from './fit';
  import type { MenuView } from './widgets';

  type Show = { kind: string; origin: number; hibernate?: boolean };
  /** Kapanışın süresi; dock/mod.rs `CLOSE_MS` bundan biraz uzun. */
  const CLOSE_MS = 120;
  /** Karo paneli ilk verisini en çok bu kadar bekler: boş açılıp bir kare sonra dolmasın. */
  const DATA_MS = 150;

  let kind = $state('');
  let origin = $state(0);
  let hibernate = $state(false);
  let settings = $state<Settings | undefined>();
  const plans = $derived(!!settings && widgetOn(settings, 'agenda'));
  let motion = $state<MotionLevel>('full');
  // Her açılışta içerik yeniden okunsun diye sayaç (bileşen yeniden kurulur).
  let shown = $state(0);
  let panel: HTMLElement | undefined = $state();
  let closing: Animation | null = null;
  const tile = $derived(panelTile(kind));
  let waiting = $state(false);
  let ready = () => {};
  let demo = $state<MenuView | undefined>();
  /** Yalnız tarayıcı önizlemesi: `?kartli`. */
  let cards = $state<boolean | undefined>();

  // Renkler Dock ile aynı (Ayarlar › Dock › Tema); Piksel'de zemin, simgeler ve rakamlar da.
  const look = panelLook();
  const theme = (s: Settings | undefined) => {
    settings = s;
    if (!s) return;
    look.settings(s);
    motion = motionLevel(s.island, osReducedMotion());
  };

  async function open(next: Show | undefined) {
    if (!next?.kind) return;
    closing?.cancel();
    closing = null;
    kind = next.kind;
    origin = next.origin;
    hibernate = next.hibernate ?? false;
    const turn = ++shown;
    waiting = panelTile(kind) !== null;
    const loaded = new Promise<void>(done => (ready = done));
    await tick();
    if (waiting) {
      await Promise.race([loaded, new Promise(done => window.setTimeout(done, DATA_MS))]);
      // Beklerken başka panel açıldı ya da bu kapandı.
      if (turn !== shown || !kind) return;
      waiting = false;
      await tick();
    }
    if (!panel || closing) return;
    play(panel, [{ transform: 'translateY(10px) scale(0.92)', opacity: 0 }, { transform: 'none', opacity: 1 }], 260, motion, { easing: SPRING });
    const body = panel.querySelector('.body');
    [...(body?.children ?? [])].slice(0, 7).forEach((el, i) => {
      play(el, [{ transform: 'translateY(8px)', opacity: 0 }, { transform: 'none', opacity: 1 }], 220, motion, { delay: 70 + 25 * i });
    });
  }
  /** Kapanış animasyonu; bitince döner. Pencereyi Rust gizler. */
  async function close() {
    if (!panel || closing) return;
    const a = play(panel, [{ transform: 'none', opacity: 1 }, { transform: 'translateY(8px) scale(0.97)', opacity: 0 }], CLOSE_MS, motion, { easing: LEAVE, fill: 'both' });
    closing = a;
    await a.finished.catch(() => {});
    window.setTimeout(() => drop(a), 200);
  }
  /** Panelin kendi işi bitti (ada, Görev Yöneticisi ya da oturum açıldı): animasyonla kapanır, sonra pencere gizlenir. */
  const dismiss = () => void close().then(() => call('dock_flyout_hide'));
  /** Kapandıktan sonra içerik bırakılır: kapalı panel veri dinlemesin, bellek tutmasın. */
  function drop(from: Animation) {
    // Bu arada panel yeniden açıldıysa (kendi kapanışı sürüyor olsa da) dokunulmaz.
    if (closing === from) kind = '';
  }

  onMount(() => {
    // Zemin düz ve ada renginde (dock ile aynı); eski Windows buzlu camı kapatılır.
    void call('dock_backdrop', { on: false, pill: null });
    const loaded = call<Settings>('get_settings').then(theme);
    // İlk açılış: olay sayfa yüklenmeden önce gelmiş olabilir. Tür boşsa panel gizli hazırlanıyordur.
    void call<Show>('dock_flyout_kind').then(async s => {
      if (shown === 0) void open(s);
      if (s?.kind) return;
      await loaded;
      void warm(plans);
    });
    if (import.meta.env.DEV && !inTauri) {
      const q = new URLSearchParams(location.search);
      void import('../demo').then(m => {
        demo = q.has('tepsi') ? m.demoTrayMenu : m.demoMenu;
        cards = q.has('kartli');
        // `piksel=winter`: Piksel görünümü o renkte (dock.html ile aynı).
        theme(m.demoSettings(q));
        document.documentElement.style.setProperty('background', q.has('acik') ? '#eef0f4' : '#1d2030', 'important');
        void open({ kind: q.get('panel') ?? 'menu', origin: 140, hibernate: !q.has('beklet-yok') });
      });
    }
    const stops = [
      on<Settings>('settings://changed', theme),
      on<Show>('flyout://show', s => void open(s)),
      on('flyout://hide', () => void close()),
      // Pencere animasyonsuz gizlendi (menü seçimi, tam ekran uygulama): içerik hemen bırakılır.
      on('flyout://gone', () => {
        closing?.cancel();
        closing = null;
        kind = '';
      }),
    ];
    const esc = (e: KeyboardEvent) => e.key === 'Escape' && dismiss();
    window.addEventListener('keydown', esc);
    return () => {
      stops.forEach(stop => stop());
      window.removeEventListener('keydown', esc);
    };
  });
</script>

<!-- Tarayıcının kendi sağ tık menüsü hiç çıkmasın (yazı alanları hariç). -->
<svelte:window oncontextmenu={e => !(e.target as HTMLElement).closest?.('input, textarea') && e.preventDefault()} />

{#if kind}
  <div class="panel {look.class}" class:tight={kind === 'tray'} class:wp={tile !== null} class:still={motion !== 'full'} style:visibility={waiting ? 'hidden' : undefined} data-tone={look.tone} bind:this={panel} style={look.style} style:bottom="{FOOT}px" style:transform-origin="{origin}px 100%">
    {#key shown}
      {#if kind === 'tray'}
        <div class="body"><Tray /></div>
      {:else}
        <!-- İçeriğine göre boylanır (fit.ts); ekrana sığmazsa gövde kayar. -->
        <div class="body fit" use:fit>
          {#if kind === 'calendar'}
            <Calendar agenda={plans} />
          {:else if tile}
            <WidgetPanel id={tile} cards={cards ?? look.cards} onready={() => ready()} close={dismiss} />
          {:else if kind === 'power'}
            <Power {hibernate} />
          {:else if kind === 'tiles'}
            <Tiles {settings} />
          {:else if kind === 'menu'}
            <Menu {close} {demo} />
          {:else}
            <Volume />
          {/if}
        </div>
      {/if}
    {/key}
  </div>
{/if}

<style>
  :global(html),
  :global(body) {
    background: transparent !important;
    overflow: hidden;
    margin: 0;
    user-select: none;
  }
  .panel {
    position: fixed;
    inset: auto 0 0;
    max-height: calc(100vh - 12px);
    padding: 10px;
    display: flex;
    flex-direction: column;
    background: var(--dock-pop);
    border: 1px solid var(--dock-line);
    border-radius: 20px;
    color: var(--text);
    font-size: 13px;
  }
  /* Tepsi taşma menüsü (D6): küçük, 8 px iç boşluk (src/dock/tray.ts trayPopSize ile aynı). */
  .panel.tight {
    padding: 8px;
    border-radius: 16px;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  /* İçeriğe göre boylanan gövde (fit.ts): çocuklar doğal boyunda kalır, pencere sığmazsa gövde kayar. */
  .body.fit {
    position: relative;
    flex: 0 1 auto;
    overflow: hidden;
    scrollbar-width: thin;
  }
  /* Yalnız gerçekten sığmayınca kayar (açılış kayması kaydırma çubuğu göstermesin). */
  .body.fit:global(.scroll) {
    overflow-y: auto;
  }
  .body.fit > :global(*) {
    flex-shrink: 0;
  }
</style>
