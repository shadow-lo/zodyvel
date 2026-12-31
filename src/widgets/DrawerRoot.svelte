<script lang="ts">
  // Çekmece penceresinin kökü. Aynı pencerede üç sayfadan biri vardır: widget paneli, AI geçişi, bilgisayar görünümü.
  // Hangisinin açılacağını Rust söyler (`DrawerView.kind`); yalnız onun kodu iner. Rust'ın açma, kapama ve bekletme
  // haberleri buraya gelir, sayfaya iletilir. Pencere hazır beklerken (`drawer://rest`) sayfa kaldırılır: veri akışı,
  // zamanlayıcı ve çizim kalmaz.
  import { onMount, tick, type Component } from 'svelte';
  import { call, inTauri, on } from '../lib/ipc';
  import type { DrawerKind, Settings } from '../lib/types';
  import { wd } from './data-core.svelte';
  import type { DrawerView } from './drawer-layout';
  import type { WidgetId } from './model';
  import { opens } from './rail/kinds';

  interface Page {
    open(view: DrawerView): void;
    close(): void;
    gone(): void;
  }
  type Loaded = Component<{ done: (turn: number) => void }, Page>;
  const PAGES: Record<DrawerKind, () => Promise<{ default: Loaded }>> = {
    widgets: () => import('./Drawer.svelte'),
    ai: () => import('./rail/AiRail.svelte'),
    system: () => import('./rail/SystemRail.svelte'),
  };

  let shown = $state.raw<{ kind: DrawerKind; View: Loaded } | null>(null);
  let page = $state<Page>();
  /** Rust'ın açık bildiği görünüm; sayfasına söylendi mi. */
  let view: DrawerView | null = null;
  let told = false;

  /** Sayfayı indirir ve kurar; ayarları (AI'da oturumları da) okununca hazırdır: açıldıktan sonra büyüyüp yer
   *  değiştirmesin. En çok yarım saniye beklenir. */
  async function ready(kind: DrawerKind): Promise<void> {
    if (shown?.kind !== kind) {
      const { default: View } = await PAGES[kind]();
      if (view && view.kind !== kind) return;
      // İnerken aynı sayfa başka bir çağrıyla kurulmuş olabilir: verisi bir daha okunmaz.
      if (shown?.kind !== kind) {
        page?.gone();
        wd.baseRead = wd.aiRead = false;
        shown = { kind, View };
      }
    }
    await tick();
    const late = performance.now() + 500;
    while (!(wd.baseRead && (kind !== 'ai' || wd.aiRead)) && performance.now() < late) await new Promise(next => setTimeout(next, 8));
  }
  async function open(next: DrawerView | null): Promise<void> {
    if (!next) return;
    view = next;
    told = false;
    await ready(next.kind);
    if (view !== next) return;
    told = true;
    page?.open(next);
  }
  function done(turn: number): void {
    if (view?.turn === turn) view = null;
    void call('widgets_drawer_hidden', { turn });
  }
  function close(): void {
    if (told) page?.close();
    // Sayfa daha açılmadan kapandı: oynatılacak bir şey yok.
    else if (view) done(view.turn);
  }
  /** Rust pencereyi animasyonsuz gizledi (çentik sürükleniyor, kenar değişti). */
  function gone(): void {
    view = null;
    page?.gone();
  }
  function rest(): void {
    if (!view) shown = null;
  }

  /** Açılış haberi, pencere daha yüklenirken gelmiş olabilir. Açık değilse pencere önceden kurulmuştur: çentiğin açacağı
   *  sayfa hazırlanır. */
  async function begin(): Promise<void> {
    const now = await call<DrawerView | null>('widgets_drawer_view');
    if (now && (!view || now.turn > view.turn)) return open(now);
    const s = await call<Settings>('get_settings');
    if (s && !view) await ready(opens(s));
  }

  /** Tarayıcı önizlemesi (pnpm dev, /widgets-drawer.html): ?ray=ai|system, ?sol, ?yer=0…100, ?kisayol=todos; aç/kapat: `drawer` olayı. */
  function demo(): void {
    const q = new URLSearchParams(location.search);
    const kind = (q.get('ray') ?? 'widgets') as DrawerKind;
    const only = q.get('kisayol') as WidgetId | null;
    const bounds = { top: 18, bottom: innerHeight - 18 };
    let turn = 1;
    const next = (): DrawerView => ({
      ...bounds, turn, kind, only, side: q.has('sol') ? 'left' : 'right', offset: only ? 42 : 0,
      center: kind === 'widgets' ? innerHeight * 0.46 : 48 + ((innerHeight - 96) * Number(q.get('yer') ?? 46)) / 100,
      notch: kind === 'widgets' ? (only ? 200 : 124) : 60, logo: __LOGO__,
    });
    void open(next());
    // Kapanırken gelen olay hareketi yarıda döndürür.
    let up = true;
    window.addEventListener('drawer', () => {
      up = !up;
      if (!up) return close();
      turn++;
      void open(next());
    });
  }

  onMount(() => {
    const stops = [on<DrawerView | null>('drawer://open', open), on('drawer://close', close), on('drawer://hidden', gone), on('drawer://rest', rest)];
    if (inTauri) void begin();
    else demo();
    return () => stops.forEach(stop => stop());
  });
</script>

{#if shown}
  <shown.View bind:this={page} {done} />
{/if}
