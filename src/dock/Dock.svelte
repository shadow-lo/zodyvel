<script lang="ts">
  // Dock (D1 + D2): ekranın altında app bar olarak yer ayıran şerit (eskiz: design/secilen-dock-widget-ada.html). Zody
  // · Başlat · arama | sabitler + açık uygulamalar | widget karoları | tepsi · ses · saat · güç. Dört görünüm: Kapsül
  // (tek yüzen parça), Üç ada (üç yüzen parça), Köşeler (üç yüzen parça; karolar solda, Başlat ve sistem sağda,
  // corners.ts), Çubuk (soldan sağa bant). İki boy: büyük (76 px) ve küçük (48 px, karolar dar). Bütün renkler temadan
  // (lib/theme.ts, base.css --dock-*). Sabitler ortak liste (src/lib/pins.ts). Hareket yalnız transform/opacity ve
  // yalnız bir şey değişince (flip.ts, kural 2). Ortak store.svelte.ts içe alınmaz: dock penceresinin izinleri
  // (scripts/capabilities.mjs) yalnız burada ve widget verisinde (src/widgets/data.svelte.ts) geçen komutlarla sınırlı
  // kalsın.
  import { onMount, tick, untrack } from 'svelte';
  import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
  import { call, callOrThrow, inTauri, on, send } from '../lib/ipc';
  import { motionLevel, osReducedMotion, type MotionLevel } from '../lib/motion';
  import { pinLetter } from '../lib/pins';
  import Px from '../island/parts/Px.svelte';
  import { led, pixelToneById } from '../lib/pixel';
  import { providePixel } from '../lib/pixel-look';
  import { applyTheme } from '../lib/theme';
  import { defaultSettings, type Settings } from '../lib/types';
  import Zody from '../mascot/Zody.svelte';
  import type { ZodyMood } from '../lib/types';
  import { drink, musicControl, todayOp, watchLimits, wd } from '../widgets/data.svelte';
  import { timerWidget, todosWidget } from '../widgets/model';
  import { useStreams } from '../widgets/streams.svelte';
  import { SnowShow } from './dock-snow';
  import DockSnow from './DockSnow.svelte';
  import DockTile from './DockTile.svelte';
  import { layoutCorners } from './corners';
  import { panelKind, panelTile, pressOf } from './panel-kind';
  import { dockLook, paintStrip, TILE_SNOW, type DockTheme, type Side } from './pixel-dock';
  import { CPU_KEEP, isHot, needed, type TileAct, type TileData } from './tile-view';
  import { cleanTiles, layoutTiles, lookOf, reorder, TILE_IDS, TILES, type Looks, type TileId } from './tiles';
  import { clockText, msToNextMinute } from './clock';
  import { EASE, flip, FLIP_MS, LEAVE, play, snap } from './flip';
  import { dragGroup, dragTo, makeRoom, moveInGroup } from './group';
  import { EMPTY_ZODY, zodyLine, zodyTitle, type DockZody } from './zody';
  import {
    badgePollMs,
    badgeText,
    splitTray,
    TRAY_POLL_MS,
    trayPopSize,
    type Badges,
    type TrayItem,
    type TrayList,
  } from './tray';


  type Item = { key: string; pinId: string | null; name: string; windows: number[]; active: boolean; flashing: boolean };

  // Zody modülü (D7): adanın durumu; ada değişince `dock://zody` ile gelir, burada zamanlayıcı yok.
  let zody = $state<DockZody>(EMPTY_ZODY);
  const MOOD: Record<DockZody['state'], ZodyMood> = { idle: 'idle', working: 'working', approval: 'attention', done: 'done', error: 'error' };
  /** Ada bu dock'taki Zody'den açık ("Zody'yi Dock'ta aç"): Zody basılı görünür. */
  let zodyOpen = $state(false);
  let zodySent = '';
  const mood = $derived<ZodyMood>(zody.state === 'idle' && zody.music ? 'music' : MOOD[zody.state]);
  const zodyText = $derived(zodyTitle(zody));

  let now = $state(new Date());
  const clock = $derived(clockText(now));
  let items = $state<Item[]>([]);
  // Sürüklenen simge (aşağıda "Sürükle-sırala").
  type Drag = { key: string; from: number; to: number; group: string[]; pitch: number; box: Rect; startX: number; startY: number; dx: number; dy: number; moved: boolean; off: boolean; drop: boolean };
  let drag = $state<Drag | null>(null);
  let icons = $state<Record<string, string | null>>({});
  const asked = new Set<string>();

  // Ses simgesi (D2.5): durum açılışta bir kez okunur, sonra paneldeki değişiklik `dock://volume` ile gelir.
  let volume = $state<{ level: number; muted: boolean } | null>(null);
  // Tepsi ve rozetler (D6): yalnız dock dışarıdayken ve sayfa görünürken yoklanır; çekilince/gizlenince durur.
  let tray = $state<TrayItem[]>([]);
  let trayVersion: number | null = null;
  const trayParts = $derived(splitTray(tray));
  let trayOpen = $state(false);
  let badges = $state<Record<string, number>>({});
  let badgesLive = false;
  let pageVisible = $state(typeof document === 'undefined' || document.visibilityState === 'visible');

  // Saklanma (D3): Rust pencereyi taşır; burada yalnız kayma (transform) ve çekilmiş şeridin fare bekleyişi.
  type Shape = 'out' | 'tucked' | 'gone';
  // Bu dock'un pencere etiketi: `dock` (ana ekran) ya da `dock-at-<ekran>` (D3b).
  const me = inTauri ? getCurrentWebviewWindow().label : 'dock';
  let shape = $state<Shape>('out');
  // Çekilmişken dışarı çıkarken bir kare aşağıda başlayıp yerine kayar.
  let entering = $state(false);
  let edgeTimer = 0;
  function setShape(next: Shape) {
    if (next === 'out' && shape !== 'out') {
      entering = true;
      requestAnimationFrame(() => requestAnimationFrame(() => (entering = false)));
    }
    shape = next;
  }
  // Görünüm (D5): Kapsül, Üç ada ve Köşeler yüzer (uygulama büyütülünce alta gizlenir), Çubuk soldan sağa düz bant.
  // Zemin düz ve opak: ekran örneği, bulanıklık ve katman yok. Eski Windows bulanıklığı açılışta kapatılır.
  type Style = 'pill' | 'islands' | 'corners' | 'bar';
  let style = $state<Style>('pill');
  // Boy ve widget karoları; dock çekilince ya da sayfa gizlenince verileri de durur.
  type Prefs = { style?: Style; size?: 'large' | 'compact'; widgets?: string[]; looks?: Looks; searchButton?: boolean; theme?: DockTheme };
  /** Ayarlar › Dock › Arama tuşu (varsayılan açık). */
  let searchButton = $state(true);
  let large = $state(true);
  let chosen = $state<TileId[]>([]);
  let looks = $state<Looks>({});
  let room = $state(0);
  /** Köşeler'de uygulamalar iki yanın arasına sığmayınca düğmenin küçülen boyu; yoksa null. */
  let tight = $state<number | null>(null);
  function prefs(p: Prefs) {
    style = p.style ?? 'pill';
    large = p.size !== 'compact';
    const next = cleanTiles(p.widgets);
    if (next.join() !== chosen.join()) chosen = next;
    looks = p.looks ?? {};
    searchButton = p.searchButton ?? true;
    dockTheme = p.theme ?? 'same';
  }
  // Tema (Ayarlar › Dock › Tema): adayla aynı, sade ya da Piksel. Yalnız görünüş; yer ve boy değişmediği için hareket ve
  // yeniden ölçüm yok.
  let dockTheme = $state<DockTheme>('same');
  let appearance = $state.raw<Settings['appearance'] | null>(null);
  const look = $derived(appearance && dockLook(dockTheme, appearance.layout));
  const pixel = $derived(look?.pixel ?? false);
  const tone = $derived(pixelToneById(appearance?.pixelTone));
  providePixel({
    get on() { return pixel; },
    get tone() { return tone; },
  });
  $effect(() => {
    if (appearance && look) applyTheme(appearance.theme, appearance.surface, look.layout, appearance.pixelTone);
  });
  // Zeminin iki ucu renk başına bir kez çizilir.
  let stripL = $state<string | null>(null);
  let stripR = $state<string | null>(null);
  $effect(() => {
    if (!pixel) return;
    const stops = [paintStrip(tone, 'left', url => (stripL = url)), paintStrip(tone, 'right', url => (stripR = url))];
    return () => stops.forEach(stop => stop());
  });
  // Kış: kar yalnız iki uçta ve yalnız fare gelince kısa süre yağar (dock-snow.ts).
  const snowy = $derived(pixel && tone.effect === 'snow');
  const snow = new SnowShow();
  $effect(() => {
    snow.live = snowy && shape === 'out' && !entering && pageVisible && motion === 'full';
    return () => (snow.live = false);
  });
  $effect(() => {
    if (!snowy) return;
    const root = document.documentElement;
    root.addEventListener('pointerenter', snow.touch);
    return () => root.removeEventListener('pointerenter', snow.touch);
  });
  // Kapalı modülün karosu hiç çizilmez.
  const ready = $derived<Record<TileId, boolean>>({
    ai: wd.agentsOn,
    music: wd.musicOn,
    weather: wd.weatherOn && wd.weatherCity !== '',
    water: wd.waterOn,
    system: wd.systemOn,
    todos: wd.todosOn,
    timer: wd.timerOn,
    github: true,
    calendar: wd.todayOn,
  });
  // Karoların verisi: `wd` ve Zody özetinin karoya giden kısmı (tile-view.ts `TileData`).
  let cpu = $state<number[]>([]);
  let hot = $state(false);
  const tileData: TileData = {
    get now() { return wd.now; },
    get zody() { return zody; },
    get limits() { return wd.limits; },
    get music() { return wd.music; },
    get artUrl() { return wd.artUrl; },
    get weather() { return wd.weather; },
    get glasses() { return wd.glasses; },
    get waterGoal() { return wd.waterGoal; },
    get waterFrom() { return wd.waterFrom; },
    get waterTo() { return wd.waterTo; },
    get load() { return wd.load; },
    get cpu() { return cpu; },
    get todos() { return wd.today?.todos ?? []; },
    get meters() { return wd.today?.meters ?? []; },
    get events() { return wd.today?.events ?? []; },
    get nobet() { return wd.nobet; },
  };
  // Her ölçümde son bir dakika kayar; ölçüm durunca (karo yok, dock çekik) geçmiş de bırakılır.
  $effect(() => {
    const load = wd.load;
    untrack(() => {
      cpu = load ? [...cpu, load.cpu].slice(-CPU_KEEP) : [];
      hot = isHot(load, hot);
    });
  });
  // --- Düzenleme kipi (Rust dock::edit): karolar sürüklenir ve kaldırılır, seçilenin ayarı panelde (flyout/Tiles.svelte).
  // Dock o sırada çekilmez. "Bitti", Esc ya da panelin kapanması bitirir. ---
  let editing = $state(false);
  let panelOpen = $state(false);
  /** Panelde açık olan karo. */
  let pick = $state<TileId | null>(null);
  let held = $state<{ id: TileId; x: number; dx: number } | null>(null);
  const usable = $derived(chosen.filter(id => ready[id]));
  /** Koşulu şu an sağlanmayanlar: düzenlerken soluk durur, sonra hiç yer tutmaz. */
  const idle = $derived(usable.filter(id => lookOf(looks, id).need && !needed(id, tileData, hot)));
  const placed = $derived(layoutTiles(editing ? usable : usable.filter(id => !idle.includes(id)), room, looks, !large));
  const tiles = $derived(placed.map(t => t.id));
  // Çizilenlerin yanında, "gerekince" çıkacakların verisi de akar (yoksa ne zaman gerektiği bilinmez).
  const live = $derived(shape === 'out' && pageVisible ? usable.filter(id => tiles.includes(id) || lookOf(looks, id).need) : []);
  // Zody'nin durumları özetle gelir; ajan akışı istenmez. Temayı Dock kendi uygular (Ayarlar › Dock › Tema).
  useStreams(() => live.filter(id => id !== 'ai'), false);
  const hasLimits = $derived(live.includes('ai'));
  $effect(() => (hasLimits ? watchLimits() : undefined));

  // Panel, sığmayan ya da daralan karoyu listesinde söyler.
  $effect(() => {
    if (panelOpen && me === 'dock') send('dock://placed', Object.fromEntries(placed.map(t => [t.id, t.form])));
  });

  /** Paneli açık karo (bu ekranın dock'unda); çerçevesi vurgulu durur. */
  let openTile = $state<TileId | null>(null);
  /** Karonun kendi paneli, karonun üstünde; aynı karoya tekrar basınca kapanır (Rust). */
  const openPanel = (id: TileId) => openFlyout(`[data-tile="${id}"]`, panelKind(id));
  /** Karoya tıklandı: ayarına göre paneli ya da widget'ın kendi işi. Küçük düğmeler her zaman kendi işini yapar;
   *  yapılacak iş yoksa panel açılır. */
  function act(id: TileId, what: TileAct) {
    const todo = what === 'press' ? pressOf(id, lookOf(looks, id), !!wd.music?.canToggle) : what;
    if (todo === 'panel') openPanel(id);
    else if (todo === 'session') void callOrThrow('dock_ai_focus').catch(() => openPanel(id));
    else if (todo === 'taskmgr') void call('open_task_manager');
    else if (todo === 'calendar') openFlyout(`[data-tile="${id}"]`, 'calendar');
    else if (todo === 'drink' || todo === 'undo') void drink(todo === 'drink' ? 1 : -1);
    else if (todo === 'todo') {
      const next = todosWidget(wd.today?.todos ?? [], 1).rows[0];
      if (next && !next.done) void todayOp({ op: 'toggleTodo', id: next.id });
      else openPanel(id);
    } else if (todo === 'timer') {
      const t = timerWidget(wd.today?.meters ?? [], Date.now());
      if (t) void todayOp({ op: t.running ? 'timerPause' : 'timerStart', id: t.id });
      else openPanel(id);
    } else musicControl(todo);
  }
  function saveTiles(widgets: TileId[]) {
    chosen = widgets;
    void call('dock_tiles', { widgets, looks: $state.snapshot(looks) });
  }
  /** Paneli açar ve karoyu seçer (sağ tık, düzenlerken tıklama, "Ayarla"). */
  async function adjust(id: TileId | null) {
    pick = id ?? pick ?? tiles[0] ?? null;
    if (panelOpen) return send('dock://pick', pick);
    if (!inTauri) editing = true;
    await call('widgets_edit', { target: 'dock', on: true });
    void call('dock_flyout', { kind: 'tiles', left: window.innerWidth / 2, width: 0 });
  }
  function tileDown(event: PointerEvent, id: TileId) {
    if (!editing || event.button !== 0) return;
    held = { id, x: event.clientX, dx: 0 };
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }
  function tileMove(event: PointerEvent) {
    if (held) held.dx = event.clientX - held.x;
  }
  function tileUp() {
    if (!held) return;
    const { id, dx } = held;
    held = null;
    if (Math.abs(dx) < 6) return void adjust(id);
    const centers: Partial<Record<TileId, number>> = {};
    for (const t of tiles) {
      const el = dk?.querySelector<HTMLElement>(`[data-tile="${t}"]`);
      if (el) centers[t] = el.offsetLeft + el.offsetWidth / 2;
    }
    const next = reorder(chosen, tiles, id, centers[id]! + dx, centers);
    if (next.join() !== chosen.join()) saveTiles(next);
  }
  function edit(on: boolean) {
    if (!inTauri) editing = on;
    void call('widgets_edit', { target: 'dock', on });
  }
  /** Karo ayracının payı: çizgi, iki yanı ve en geniş aralık. */
  const SEP_W = 20;
  /** Karolara kalan yer: ekran genişliği eksi dock'un geri kalanı (uygulamalar doğal genişliğiyle sayılır). */
  function measure() {
    if (!dk) return;
    if (style === 'corners') return measureCorners(dk);
    tight = null;
    let used = 28;
    for (const row of dk.querySelectorAll<HTMLElement>('.row')) {
      const rs = getComputedStyle(row);
      const gap = parseFloat(rs.columnGap) || 0;
      // Kenar boşlukları ve bir sonraki parçayla arası.
      used += 2 * parseFloat(rs.paddingLeft) + 10;
      for (const el of row.children as Iterable<HTMLElement>) {
        // Karoların ayracı yalnız karo varken çizilir: ölçüye girseydi dar yerde karo sığar, ayraç çıkınca sığmaz,
        // ayraç gidince yine sığardı. Payı aşağıda hep ayrılır.
        if (el.dataset.tile !== undefined || el.dataset.k === 'g3') continue;
        const own = el.classList.contains('apps') ? [...el.children].reduce((n, c) => n + (c as HTMLElement).offsetWidth + 2, 0) : el.offsetWidth;
        const m = getComputedStyle(el);
        used += own + parseFloat(m.marginLeft) + parseFloat(m.marginRight) + gap;
      }
    }
    // Panel kapalıyken düzenlenirse "Ayarla" ve "Bitti" için pay.
    room = window.innerWidth - used - SEP_W - (editing && !panelOpen ? 150 : 0);
  }
  /** Köşeler: karolar uygulamalarla sol köşe arasına, uygulamalar iki köşenin arasına sığar. */
  function measureCorners(root: HTMLElement) {
    const zodyEl = root.querySelector<HTMLElement>('[data-k="zody"]');
    const right = root.querySelector<HTMLElement>('[data-k="bar-r"]');
    if (!zodyEl || !right) return;
    const row = getComputedStyle(zodyEl.parentElement!);
    const pad = 2 * parseFloat(row.paddingLeft);
    const gap = parseFloat(row.columnGap) || 0;
    // Yalnız parçanın içindekiler: kaybolurken çizilen kopyalar (flip.ts `leave`) yer tutmaz.
    const edits = [...root.querySelectorAll<HTMLElement>('.row > .edit')].reduce((n, e) => n + e.offsetWidth + gap, 0);
    const button = large ? 50 : 36;
    const next = layoutCorners({
      screen: window.innerWidth,
      face: pad + zodyEl.offsetWidth + edits,
      system: right.offsetWidth,
      pad,
      apps: items.length,
      button,
      empty: items.length ? 0 : root.querySelector<HTMLElement>('.apps')?.offsetWidth,
    });
    room = next.room;
    tight = next.button < button ? next.button : null;
  }
  $effect(() => {
    if (inTauri) void call('dock_backdrop', { on: false, pill: null, tint: null });
  });
  // Tıklama alanı (D5): yüzen görünümler dışarıdayken pencere parçaların alanına kırpılır; aradaki ve yanlardaki
  // boşluğa tıklayınca alttaki uygulama alır. Çubukta, çekilmişken, kayarken, bir hareket ya da sürükleme sürerken
  // bütün pencere (kırpma hareketi kesmesin).
  let dk: HTMLElement | undefined = $state();
  let regionTimer = 0;
  let clipped = false;
  type Rect = { left: number; top: number; width: number; height: number };
  /** Öğenin dock penceresindeki yeri, süren hareketten bağımsız. */
  function boxOf(el: HTMLElement): Rect {
    let left = 0;
    let top = 0;
    for (let e: HTMLElement | null = el; e && e !== dk; e = e.offsetParent as HTMLElement | null) {
      left += e.offsetLeft;
      top += e.offsetTop;
    }
    return { left, top, width: el.offsetWidth, height: el.offsetHeight };
  }
  function unclip() {
    window.clearTimeout(regionTimer);
    if (!inTauri || !clipped) return;
    clipped = false;
    void call('dock_region', { pills: [] });
  }
  function region() {
    window.clearTimeout(regionTimer);
    if (!inTauri) return;
    if (style === 'bar') {
      clipped = false;
      void call('dock_region', { pills: [] });
      return;
    }
    // İnerken kırpmayı Rust yönetir (appbar.rs `place`): kayma bitince pencere ince şeride kırpılır.
    if (shape !== 'out' || entering || drag?.moved) return;
    // Hareket bitince parçaların son yerine oturur.
    regionTimer = window.setTimeout(() => {
      if (!dk || style === 'bar' || shape !== 'out' || drag?.moved) return;
      const radius = large ? 25 : 16;
      const pills = [...dk.querySelectorAll<HTMLElement>('.bar')].map(b => ({ ...boxOf(b), radius }));
      clipped = pills.length > 0;
      void call('dock_region', { pills });
    }, FLIP_MS + 20);
  }
  $effect(() => {
    void style;
    void shape;
    void entering;
    region();
  });
  $effect(() => {
    if (!dk) return;
    const resized = () => {
      measure();
      region();
    };
    window.addEventListener('resize', resized);
    return () => window.removeEventListener('resize', resized);
  });

  // Parçanın eni düzen değişmeden de değişebilir (saat, tarih): eski kırpma kenarları keserdi. Yalnız boy değişince
  // çalışır.
  $effect(() => {
    void style;
    if (!dk || !inTauri) return;
    const sizes = new ResizeObserver(() => {
      if (untrack(() => shape !== 'out' || entering)) return;
      unclip();
      region();
      void report();
    });
    for (const bar of dk.querySelectorAll('.bar')) sizes.observe(bar);
    return () => sizes.disconnect();
  });

  // --- Hareket (flip.ts): düzen değişmeden hemen önce yerler ölçülür, çizildikten sonra her öğe eski yerinden kayar.
  // İlk çizimde ve dock çekilmişken hareket yok. ---
  let motion = $state<MotionLevel>('full');
  let settled = false;
  let lastStyle: Style | null = null;
  const layout = $derived(
    [style, large, searchButton, editing, panelOpen, tight, items.map(i => i.key).join(), placed.map(t => t.id + t.form).join(), trayParts.shown.map(t => t.id).join(), trayParts.hidden.length > 0, held === null, !drag?.moved].join('|'),
  );
  $effect.pre(() => {
    void layout;
    if (!dk) return;
    const root = dk;
    const before = settled && untrack(() => shape) === 'out' ? snap(root) : null;
    // Büyüyen parça, sürerken kırpılmasın.
    untrack(unclip);
    void tick().then(() => {
      if (!before) lastStyle = style;
      else if (lastStyle !== style) {
        // Görünüm değişti: parçalar tek tek alttan yükselir (yaysız: taşan yay pencerenin üst kenarında kesilirdi).
        lastStyle = style;
        root.querySelectorAll('.bar').forEach((bar, i) =>
          play(bar, [{ transform: 'translateY(90px)' }, { transform: 'none' }], 360, motion, { delay: i * 50 }),
        );
      } else flip(root, before, motion);
      region();
    });
  });

  // Fare şeride dayanıp kısa süre kalırsa dock çıkar (kenar boyunca geçen fare çağırmaz).
  function edgeEnter() {
    window.clearTimeout(edgeTimer);
    edgeTimer = window.setTimeout(() => void call('dock_reveal'), 120);
  }
  function edgeLeave() {
    window.clearTimeout(edgeTimer);
  }

  /** Saatin ya da karonun üstünde açılır panel (aynı düğmeye tekrar basınca kapanır). */
  function openFlyout(at: string, kind: string) {
    const r = dk?.querySelector(at)?.getBoundingClientRect();
    if (r) void call('dock_flyout', { kind, left: r.left, width: r.width });
  }
  function flyout(event: MouseEvent, kind: 'calendar' | 'volume' | 'power') {
    const r = (event.currentTarget as HTMLElement).getBoundingClientRect();
    void call('dock_flyout', { kind, left: r.left, width: r.width });
  }
  // Ses simgesinin üstünde tekerlek: ±2.
  function wheel(event: WheelEvent) {
    if (!volume) return;
    const level = Math.max(0, Math.min(100, volume.level + (event.deltaY < 0 ? 2 : -2)));
    volume = { level, muted: level === 0 ? volume.muted : false };
    void call('controls_volume', { level, muted: null });
  }

  // --- Tepsi ve rozetler (D6) ---
  async function loadTray() {
    const r = await call<TrayList>('dock_tray_list', { since: trayVersion });
    if (!r) return;
    trayVersion = r.version;
    if (r.items) tray = r.items;
  }
  async function loadBadges() {
    const r = await call<Badges>('dock_badges');
    if (!r) return;
    badgesLive = r.live;
    badges = r.counts;
  }
  $effect(() => {
    if (!inTauri || shape !== 'out' || !pageVisible) return;
    void loadTray();
    void loadBadges();
    const trayTimer = window.setInterval(loadTray, TRAY_POLL_MS);
    let badgeTimer = 0;
    let alive = true;
    const nextBadges = () => {
      if (alive) badgeTimer = window.setTimeout(() => void loadBadges().then(nextBadges), badgePollMs(badgesLive));
    };
    nextBadges();
    const off = on('dock://notifs', () => void loadBadges());
    return () => {
      alive = false;
      window.clearInterval(trayTimer);
      window.clearTimeout(badgeTimer);
      off();
    };
  });
  // Sol tık simgenin uygulamasını, sağ tık uygulamanın kendi tepsi menüsünü açar; Shift + sağ tık kısa menümüzü.
  function trayClick(t: TrayItem, right: boolean, event?: MouseEvent) {
    event?.preventDefault();
    const r = (event?.currentTarget as HTMLElement | undefined)?.getBoundingClientRect();
    void call('dock_tray_click', { id: t.id, right, short: event?.shiftKey ?? false, left: r?.left ?? null, width: r?.width ?? null });
  }
  // "^": gizli simgeler paneli; sol kenarı düğmeyle hizalı (eskiz: 4 px sola), Rust ortayı `left + width / 2` alır.
  function trayMenu(event: MouseEvent) {
    const r = (event.currentTarget as HTMLElement).getBoundingClientRect();
    const size = trayPopSize(trayParts.hidden.length);
    void call('dock_flyout', { kind: 'tray', left: r.left - 4, width: size.width, height: size.height });
  }

  const theme = (s: Settings | undefined) => {
    if (!s) return;
    appearance = s.appearance;
    motion = motionLevel(s.island, osReducedMotion());
  };

  function icon(key: string): string | null {
    if (!asked.has(key)) {
      asked.add(key);
      void call<string | null>('dock_icon', { key }).then(url => (icons[key] = url ?? null));
    }
    return icons[key] ?? null;
  }

  // Sabit adı ya da hedefi değişince simge yeniden istensin.
  function setItems(next: Item[]) {
    // Sürüklerken gelen liste bırakınca yeniden istenir (düğmeler elin altından kaymasın).
    if (drag) {
      stale = true;
      return;
    }
    for (const it of next) {
      const old = items.find(i => i.key === it.key);
      if (old && old.name !== it.name) asked.delete(it.key);
      // Simgesi okunamamış uygulamanın penceresi açılınca bir daha denenir (güncellenirken simgesi bir an yoktur).
      if (old && icons[it.key] === null && old.windows.length !== it.windows.length) asked.delete(it.key);
    }
    // Kapanan uygulamanın simgesi tutulmaz; ilk seferde okunamadıysa yeniden açılınca bir daha denenir.
    for (const key of [...asked]) {
      if (next.some(i => i.key === key)) continue;
      asked.delete(key);
      delete icons[key];
    }
    items = next;
  }

  // --- Sürükle-sırala (HTML5 sürükle-bırak dosya bırakmayla çakıştığı için işaretçi olayları). Sabitler kendi
  // aralarında, sabitlenmemiş açık uygulamalar kendi aralarında (src/dock/group.ts). Simge fareyi izler, diğerleri
  // yer açar. Sabit bir simge dock'tan yukarı çekilip bırakılırsa dock'tan çıkar. ---
  let ghost: HTMLElement | undefined = $state();
  let suppressClick = false;
  let stale = false;
  /** Simge bu kadar yukarı çekilince (px) dock'tan çıkarılmak üzere. */
  const OFF_Y = 56;

  function down(event: PointerEvent, it: Item) {
    if (event.button !== 0) return;
    const g = dragGroup(items, it.key);
    if (!g) return;
    const el = event.currentTarget as HTMLElement;
    const box = boxOf(el);
    drag = {
      key: it.key, from: g.from, to: g.from, group: g.group.map(i => i.key), pitch: box.width + 2, box,
      startX: event.clientX, startY: event.clientY, dx: 0, dy: 0, moved: false, off: false, drop: false,
    };
    el.setPointerCapture(event.pointerId);
  }
  function move(event: PointerEvent) {
    if (!drag || drag.drop) return;
    const dx = event.clientX - drag.startX;
    const dy = event.clientY - drag.startY;
    if (!drag.moved) {
      if (Math.hypot(dx, dy) <= 6) return;
      drag.moved = true;
      window.clearTimeout(peekTimer);
      peekHide();
      unclip();
    }
    // Pencere yalnız dock şeridi kadar: simge şeridin içinde kalır, yukarı çekilince soluklaşır.
    drag.dx = Math.max(-drag.box.left, Math.min(window.innerWidth - drag.box.left - drag.box.width, dx));
    drag.dy = Math.max(-drag.box.top + 3, Math.min(window.innerHeight - drag.box.top - drag.box.height, dy));
    drag.off = drag.key.startsWith('pin:') && dy < -OFF_Y;
    drag.to = drag.off ? drag.group.length - 1 : dragTo(drag.from, dx, drag.pitch, drag.group.length);
  }
  function endDrag() {
    drag = null;
    if (!stale) return;
    stale = false;
    void call<Item[]>('dock_tasks').then(list => list && setItems(list));
  }
  function up() {
    if (!drag || drag.drop) return;
    const d = drag;
    if (!d.moved) return endDrag();
    suppressClick = true;
    window.setTimeout(() => (suppressClick = false));
    d.drop = true;
    const here = `translate(${d.dx}px, ${d.dy}px)`;
    if (d.off) {
      const done = () => {
        items = items.filter(i => i.key !== d.key || i.windows.length > 0);
        endDrag();
      };
      void call('dock_unpin', { key: d.key });
      if (!ghost) return done();
      void play(ghost, [{ transform: `${here} scale(1.12)`, opacity: 0.55 }, { transform: `${here} scale(0.4)`, opacity: 0 }], 200, motion, { easing: LEAVE, fill: 'both' }).finished.then(done, done);
      return;
    }
    const slot = `translate(${(d.to - d.from) * d.pitch}px, 0)`;
    const done = () => {
      if (d.to !== d.from) {
        items = moveInGroup(items, d.key, d.to);
        void call('dock_move', { key: d.key, to: d.to });
      }
      endDrag();
    };
    if (!ghost) return done();
    void play(ghost, [{ transform: `${here} scale(1.12)` }, { transform: slot }], 170, motion, { easing: EASE, fill: 'both' }).finished.then(done, done);
  }
  /** Sürükleme sürerken düğmenin kayması (sürüklenenin boş yeri hedefe gider). */
  function slide(key: string): string | undefined {
    if (!drag?.moved) return undefined;
    const i = drag.group.indexOf(key);
    const by = i < 0 ? 0 : makeRoom(i, drag.from, drag.to);
    return by ? `translateX(${by * drag.pitch}px)` : undefined;
  }

  function click(it: Item) {
    if (suppressClick) {
      suppressClick = false;
      return;
    }
    // Önizleme Rust'ta da kapanır (dock_click); bekleyen açılış burada iptal.
    window.clearTimeout(peekTimer);
    void call('dock_click', { key: it.key });
  }
  function menu(event: MouseEvent, it: Item) {
    event.preventDefault();
    peekHide();
    const r = (event.currentTarget as HTMLElement).getBoundingClientRect();
    void call('dock_menu', { key: it.key, left: r.left, width: r.width });
  }

  // --- Pencere önizleme kartı (eskiz bölüm 2): penceresi olan simgede kısa bekleyişten sonra ayrı pencerede
  // (src-tauri/src/dock/peek.rs). Kart açıkken başka simgeye geçiş hemen. Fare simgeden ve karttan ayrılınca Rust
  // kısa süre sonra kapatır. Kapalıyken iş yok (zamanlayıcı yalnız üstüne gelince kurulur). ---
  let peekTimer = 0;
  let peekOpen = false;
  /** Kart istendi ama henüz görünmedi: ayrılınca Rust yine haber almalı. */
  let peekAsked = false;
  function peekEnter(event: PointerEvent, it: Item) {
    window.clearTimeout(peekTimer);
    if (drag || it.windows.length === 0) return peekOut();
    const el = event.currentTarget as HTMLElement;
    peekTimer = window.setTimeout(
      () => {
        const r = el.getBoundingClientRect();
        peekAsked = true;
        void call('dock_preview_show', { key: it.key, left: r.left, width: r.width });
      },
      peekOpen ? 60 : 450,
    );
  }
  function peekLeave() {
    window.clearTimeout(peekTimer);
    peekOut();
  }
  function peekOut() {
    if (peekOpen || peekAsked) void call('dock_preview_hover', { inside: false });
    peekAsked = false;
  }
  function peekHide() {
    window.clearTimeout(peekTimer);
    if (peekOpen || peekAsked) void call('dock_preview_hide');
    peekAsked = false;
  }

  // Düğme yerleri Rust'a: küçülen pencere kendi düğmesine doğru küçülür.
  async function report() {
    await tick();
    measure();
    const rects = [...(dk?.querySelectorAll<HTMLElement>('[data-key]') ?? [])].map(el => {
      const { left, width } = boxOf(el);
      return { key: el.dataset.key!, left, width };
    });
    void call('dock_layout', { rects });
    // Zody'nin yeri: ada kartı durduğu parçanın sol kenarına hizalanır. Arama tuşunun yeri: ona basış açık adayı
    // "dışarı tıklama" sayıp kapatmasın.
    const face = dk?.querySelector<HTMLElement>('[data-k="zody"]');
    const isle = face?.closest<HTMLElement>('.bar');
    if (!face || !isle) return;
    const { left, width } = boxOf(face);
    const find = dk?.querySelector<HTMLElement>('[data-k="search"]');
    const box = find ? boxOf(find) : null;
    const at = { edge: boxOf(isle).left, left, width, search: box && [box.left, box.width] };
    const key = JSON.stringify(at);
    if (key === zodySent) return;
    zodySent = key;
    void call('dock_zody_at', at);
  }
  // Yalnız genişlikleri ya da sırayı değiştiren şeyler: öndeki pencere, ses düzeyi ve karo verisi değişince yeniden
  // ölçülmez.
  const layoutSig = $derived(
    [
      large, style, searchButton, editing, panelOpen, tight, volume === null,
      trayParts.hidden.length > 0, trayParts.shown.map(t => t.id).join(),
      placed.map(t => t.id + t.form).join(),
      items.map(i => i.key).join(),
    ].join('|'),
  );
  $effect(() => {
    void layoutSig;
    void report();
  });

  onMount(() => {
    // Canlılık yoklaması (D6, src-tauri/src/dock/guard.rs): Rust iki saniyede bir çağırır, yanıt gelmezse Windows
    // görev çubuğunu geri getirir. Yalnız ana dock yoklanır; diğerlerinde tanımlı olması zararsız.
    (window as unknown as { __dockPing?: (n: number) => void }).__dockPing = n => void call('dock_pong', { n });
    void call<DockZody>('dock_zody_get').then(z => z && (zody = z));
    void call<Settings>('get_settings').then(theme);
    const first = [
      call<Item[]>('dock_tasks').then(list => list && setItems(list)),
      call<{ prefs: Prefs }>('dock_get').then(d => d && prefs(d.prefs)),
    ];
    // İlk çizim bittikten sonraki değişiklikler hareketli.
    void Promise.allSettled(first).then(() => window.setTimeout(() => (settled = true), 600));
    void call<Shape>('dock_shape').then(s => s && setShape(s));
    void call<boolean>('dock_editing').then(e => (editing = e ?? editing));
    // Tarayıcı önizlemesi (pnpm dev): örnek uygulamalar; uygulama derlemesine girmez.
    if (import.meta.env.DEV && !inTauri) {
      void import('./demo').then(m => {
        items = m.demoItems;
        for (const [key, url] of Object.entries(m.demoIcons)) {
          asked.add(key);
          icons[key] = url;
        }
        tray = m.demoTray;
        badges = { 'pin:tarayici': 2 };
        const q = new URLSearchParams(location.search);
        // `cok=20`: çok açık uygulama (karoların daralması).
        const many = Number(q.get('cok') ?? 0);
        if (many) items = Array.from({ length: many }, (_, i) => ({ ...m.demoItems[i % m.demoItems.length]!, key: `${m.demoItems[i % m.demoItems.length]!.key}#${i}`, active: i === 1 }));
        for (const it of items) {
          asked.add(it.key);
          icons[it.key] ??= m.demoIcons[it.key.split('#')[0]!] ?? null;
        }
        // `piksel=winter`: Piksel görünümü o renkte; `sade` ile ada Piksel iken sade Dock.
        const tone = q.get('piksel');
        appearance = { ...defaultSettings.appearance, theme: q.get('tema') ?? 'gece', surface: q.get('zemin') ?? 'siyah', layout: tone ? 'pixel' : 'tabs', pixelTone: pixelToneById(tone ?? undefined).id };
        if (q.has('acik')) document.documentElement.style.setProperty('background', '#eef0f4', 'important');
        else document.documentElement.style.setProperty('background', '#1d2030', 'important');
        prefs({ style: q.has('cubuk') ? 'bar' : q.has('uc-ada') ? 'islands' : q.has('koseler') ? 'corners' : 'pill', size: q.has('ince') ? 'compact' : 'large', searchButton: !q.has('aramasiz'), theme: q.has('sade') ? 'plain' : 'same', widgets: q.get('karo')?.split(',') ?? [...TILE_IDS], looks: Object.fromEntries((q.get('bicim')?.split(',') ?? []).map(x => x.split(':')).map(([id, form]) => [id, { form, need: false, act: false }])) });
        zody = { dots: ['waiting_approval', 'running', 'running'], sessions: 3, approvals: 1, music: false, state: 'approval', next: null };
        cpu = [22, 26, 21, 34, 41, 37, 30, 28, 45, 58, 49, 38, 33, 30, 36, 42, 37, 31, 29, 34];
        editing = q.has('duzenle');
        pick = editing ? 'system' : null;
        panelOpen = q.get('duzenle') === 'panel';
        openTile = TILE_IDS.find(id => id === q.get('acikkaro')) ?? null;
        // Denemede görünüm konsoldan değiştirilebilsin.
        Object.assign(window, { dockPrefs: prefs, dockItems: setItems });
      });
    }
    void call<{ volume: { level: number; muted: boolean } | null }>('controls_read').then(c => (volume = c?.volume ?? null));
    const stops = [
      on<Settings>('settings://changed', theme),
      on<Item[]>('dock://tasks', setItems),
      on<DockZody>('dock://zody', z => (zody = z)),
      on<{ label: string; on: boolean }>('dock://zody-open', m => m.label === me && (zodyOpen = m.on)),
      // Diğer ekranların dock'ları listeyi bu kopyayla alır (D3b); aynı liste iki kez gelse de zararsız.
      on<Item[]>('dock://tasks-all', setItems),
      on<{ level: number; muted: boolean }>('dock://volume', v => (volume = v)),
      // Her ekranın dock'u yalnız kendi şeklini alır.
      on<{ label: string; shape: Shape }>('dock://shape', m => m.label === me && setShape(m.shape)),
      on<{ prefs: Prefs }>('dock://state', d => prefs(d.prefs)),
      on<boolean>('dock://edit', e => {
        editing = e;
        held = null;
        if (!e) pick = null;
      }),
      // Hangi panel açık: tepsi ("^" düğmesinin görünümü) ve karo ayarı.
      on<{ kind: string; open: boolean; dock: string }>('dock://flyout', m => {
        trayOpen = m.kind === 'tray' && m.open;
        panelOpen = m.kind === 'tiles' && m.open;
        const tile = panelTile(m.kind);
        if (m.open) openTile = m.dock === me ? tile : null;
        else if (tile === openTile) openTile = null;
      }),
      // Panelde başka widget seçildi; panel açılınca hangisinin seçili olduğunu sorar.
      on<TileId | null>('dock://pick', id => (pick = id)),
      on('dock://pick-ask', () => {
        if (pick) send('dock://pick', pick);
        if (me === 'dock') send('dock://placed', Object.fromEntries(placed.map(t => [t.id, t.form])));
      }),
      // Ayarlar › Dock › Düzenle: panel ana ekranın dock'unda açılır.
      // Karo panelindeki "ayarla": panelin açıldığı ekranın dock'unda, o widget seçili.
      on<TileId | null>('dock://adjust', id => (id ? openTile === id : me === 'dock') && void adjust(id)),
      // Sistem paneli açılınca grafiği karonun topladığı son dakikayla başlar.
      on('dock://cpu-ask', () => openTile === 'system' && send('dock://cpu', $state.snapshot(cpu))),
      // Pencere önizleme kartı açıldı/kapandı (açıkken simgeden simgeye geçiş beklemesiz).
      on<boolean>('dock://preview', open => (peekOpen = open)),
    ];
    let timer = 0;
    const tickClock = () => {
      now = new Date();
      timer = window.setTimeout(tickClock, msToNextMinute(now));
    };
    timer = window.setTimeout(tickClock, msToNextMinute(now));
    // Uykudan dönünce saat hemen düzelsin.
    const wake = () => {
      pageVisible = document.visibilityState === 'visible';
      if (document.visibilityState === 'visible') {
        window.clearTimeout(timer);
        tickClock();
      }
    };
    document.addEventListener('visibilitychange', wake);
    window.addEventListener('resize', report);
    return () => {
      stops.forEach(stop => stop());
      window.clearTimeout(timer);
      window.clearTimeout(edgeTimer);
      window.clearTimeout(peekTimer);
      document.removeEventListener('visibilitychange', wake);
      window.removeEventListener('resize', report);
    };
  });
</script>

<svelte:window oncontextmenu={e => e.preventDefault()} />

{#snippet face()}
  <!-- Zody modülü (D7): yalnız yüz; durum yüz ifadesinde ve açıklamada, tıklayınca ada. -->
  <button class="zody" class:held={zodyOpen} data-k="zody" data-state={zody.state} title={zodyText} aria-label={zodyText} onclick={() => void call('dock_zody_open')}>
    <span class="face" aria-hidden="true"><Zody {mood} size={large ? 40 : 28} /></span>
    {#if style === 'bar'}
      <!-- Çubuk: yüzün yanında iki satır; yüzen görünümlerde yalnız yüz. -->
      <span class="zt" aria-hidden="true"><b>Zody</b><small>{zodyLine(zody, now.getHours())}</small></span>
    {/if}
  </button>
{/snippet}

{#snippet launch()}
  <!-- Başlat (D6): Windows'un kendi Başlat menüsünü açar/kapatır; simgesi temanın renginde. -->
  <button class="btn" data-k="start" title="Başlat" aria-label="Başlat" onclick={() => void call('dock_start_menu')}>
    <Px name="start" size={large ? 22 : 18}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 5h5v5H5zM14 5h5v5h-5zM5 14h5v5H5zM14 14h5v5h-5z" /></svg></Px>
  </button>
  {#if searchButton}
    <button class="btn" data-k="search" title="Ara" aria-label="Ara" onclick={() => void call('dock_search')}>
      <Px name="find" size={large ? 22 : 18}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M11 5a6 6 0 1 1 0 12 6 6 0 0 1 0-12M20 20l-4.5-4.5" /></svg></Px>
    </button>
  {/if}
{/snippet}

{#snippet apps()}
  <div class="apps" class:sorting={drag?.moved && !drag.drop} style:--b={tight && `${tight}px`} style:--ic={tight && `${Math.round(tight * 0.72)}px`} role="toolbar" aria-label="Uygulamalar">
    {#if items.length === 0}
      <span class="empty">Sabitlemek için bir programı buraya bırak</span>
    {/if}
    {#each items as it (it.key)}
      {@const src = icon(it.key)}
      {@const badge = badgeText(badges[it.key])}
      <button
        class="app"
        class:act={it.active}
        class:hold={drag?.key === it.key && drag.moved}
        class:flash={it.flashing}
        data-k="app-{it.key}"
        data-key={it.key}
        title={it.windows.length === 0 ? it.name : undefined}
        aria-label={it.windows.length > 1 ? `${it.name} (${it.windows.length} pencere)` : it.name}
        style:transform={slide(it.key)}
        onpointerenter={e => peekEnter(e, it)}
        onpointerleave={peekLeave}
        onpointerdown={e => down(e, it)}
        onpointermove={move}
        onpointerup={up}
        onpointercancel={endDrag}
        onclick={() => click(it)}
        oncontextmenu={e => menu(e, it)}
      >
        {#if src}
          <img src={src} alt="" draggable="false" />
        {:else}
          <b>{pinLetter(it.name)}</b>
        {/if}
        {#if it.windows.length > 0}<span class="run" class:on={it.active}></span>{/if}
        {#if badge}<span class="badge" aria-label={`${badges[it.key]} bildirim`}>{badge}</span>{/if}
      </button>
    {/each}
  </div>
{/snippet}

{#snippet cells()}
  {#each placed as { id, form } (id)}
    <div
      class="cell"
      class:editing
      class:sel={editing && pick === id}
      class:idle={editing && idle.includes(id)}
      class:held={held?.id === id}
      data-k="t-{id}"
      data-tile={id}
      role="group"
      aria-label={TILES[id].name}
      style:transform={held?.id === id ? `translateX(${held.dx}px)` : undefined}
      onpointerdown={e => tileDown(e, id)}
      onpointermove={tileMove}
      onpointerup={tileUp}
      onpointercancel={() => (held = null)}
      oncontextmenu={() => void adjust(id)}
    >
      <div class="in"><DockTile {id} {form} small={!large} data={tileData} act={lookOf(looks, id).act} open={openTile === id} onact={what => act(id, what)} onart={() => openPanel(id)} /></div>
      {#if editing}
        <button class="mini x" title="Kaldır" aria-label="{TILES[id].name}: kaldır" onpointerdown={e => e.stopPropagation()} onclick={() => saveTiles(chosen.filter(t => t !== id))}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 7l10 10M17 7L7 17" /></svg>
        </button>
      {/if}
    </div>
  {/each}
  {#if editing && !panelOpen}
    <button class="edit" data-k="edit-add" data-tile="" onclick={() => void adjust(null)}>Ayarla</button>
    <button class="edit done" data-k="edit-done" data-tile="" onclick={() => edit(false)}>Bitti</button>
  {/if}
{/snippet}

{#snippet system()}
  {#if tray.length > 0}
    <!-- Tepsi (D6): "^" gizli simgeleri panelde açar; görünür simgeler Windows'ta görev çubuğunda tutulanlar. -->
    <div class="tray" role="group" aria-label="Bildirim alanı">
      {#if trayParts.hidden.length > 0}
        <button class="t chev" class:open={trayOpen} data-k="tray-more" title="Gizli simgeleri göster" aria-label="Gizli simgeleri göster" aria-expanded={trayOpen} onclick={trayMenu}>
          <Px name="up"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 15l6-6 6 6" /></svg></Px>
        </button>
      {/if}
      {#each trayParts.shown as t (t.id)}
        <button class="t" data-k="tray-{t.id}" title={t.label} aria-label={t.label} onclick={() => trayClick(t, false)} oncontextmenu={e => trayClick(t, true, e)}>
          {#if t.icon}
            <img src={t.icon} alt="" draggable="false" />
          {:else}
            <b>{pinLetter(t.label)}</b>
          {/if}
        </button>
      {/each}
    </div>
  {/if}
  <button class="btn" data-k="volume" title={volume ? (volume.muted ? 'Ses kapalı' : `Ses %${volume.level}`) : 'Ses'} aria-label="Ses" onclick={e => flyout(e, 'volume')} onwheel={wheel}>
    <Px name={!volume || volume.muted || volume.level === 0 ? 'mute' : volume.level > 50 ? 'vol' : 'volLow'} size={large ? 22 : 18}><svg viewBox="0 0 24 24" aria-hidden="true">
      <path d="M4 9h4l5-4v14l-5-4H4z" />
      {#if !volume || volume.muted || volume.level === 0}
        <path d="M17 9l5 6M22 9l-5 6" />
      {:else}
        <path d="M16.5 9.5a3.5 3.5 0 0 1 0 5" />
        {#if volume.level > 50}<path d="M19 7a7 7 0 0 1 0 10" />{/if}
      {/if}
    </svg></Px>
  </button>
  <button class="clock" data-k="clock" {...led(pixel, clock.time)} title={now.toLocaleDateString('tr-TR', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })} onclick={e => flyout(e, 'calendar')}>
    {clock.time}<small>{clock.date}</small>
  </button>
  <!-- Güç (D7): kilitle, oturumu kapat, uyku, yeniden başlat, kapat (panel: flyout/Power.svelte). -->
  <button class="btn" data-k="power" title="Güç" aria-label="Güç" onclick={e => flyout(e, 'power')}>
    <Px name="power" size={large ? 22 : 18}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3.5v8M7.2 6.6a7 7 0 1 0 9.6 0" /></svg></Px>
  </button>
  <!-- Masaüstünü göster: parçanın en sağ ucunda ince alan; yeniden basınca pencereler geri gelir. -->
  <button class="desk" data-k="desk" title="Masaüstünü göster" aria-label="Masaüstünü göster" onclick={() => void call('dock_show_desktop')}></button>
{/snippet}

<!-- Karolarla sistem arasındaki ayraç (Köşeler'de ikisi ayrı parçada). -->
{#snippet split()}
  {#if tiles.length > 0 || editing}<span class="sep" data-k="g3"></span>{/if}
{/snippet}

{#snippet cornerSnow(side: Side)}
  {#if snowy}{#key large}<DockSnow {side} {large} show={snow} />{/key}{/if}
{/snippet}

{#if shape === 'tucked'}
  <!-- Çekilmiş dock: pencere alt kenarda ince şeride kırpılı; fare dayanınca çıkar. -->
  <div class="edge" role="presentation" onpointerenter={edgeEnter} onpointerleave={edgeLeave}></div>
{/if}
<nav class="dk {style === 'bar' ? 'band' : style}" class:large class:pixel class:snowy class:colors={pixel && tone.colorTabs} data-tone={pixel ? tone.id : undefined} style:--px-l={pixel ? stripL : null} style:--px-r={pixel ? stripR : null} style:--px-cap-l={snowy ? TILE_SNOW[0] : null} style:--px-cap-r={snowy ? TILE_SNOW[1] : null} class:still={motion === 'off'} class:away={shape !== 'out' || entering} class:instant={entering} aria-label="Dock" bind:this={dk}>
  {#if style === 'islands'}
    <div class="bar" data-k="bar-l"><i class="l">{@render cornerSnow('left')}</i><i class="r"></i><div class="row">{@render face()}{@render launch()}</div></div>
    <div class="bar" data-k="bar-m"><i class="l"></i><i class="r"></i><div class="row">{@render apps()}</div></div>
    <div class="bar" data-k="bar-r"><i class="l"></i><i class="r">{@render cornerSnow('right')}</i><div class="row">{@render cells()}{@render split()}{@render system()}</div></div>
  {:else if style === 'corners'}
    <div class="bar" data-k="bar-l"><i class="l">{@render cornerSnow('left')}</i><i class="r"></i><div class="row">{@render face()}{@render cells()}</div></div>
    <div class="bar" data-k="bar-m"><i class="l"></i><i class="r"></i><div class="row">{@render apps()}</div></div>
    <div class="bar" data-k="bar-r"><i class="l"></i><i class="r">{@render cornerSnow('right')}</i><div class="row">{@render launch()}<span class="sep" data-k="g1"></span>{@render system()}</div></div>
  {:else}
    <div class="bar" data-k="bar-m">
      <i class="l">{@render cornerSnow('left')}{#if style === 'bar'}{@render cornerSnow('right')}{/if}</i><i class="r">{#if style !== 'bar'}{@render cornerSnow('right')}{/if}</i>
      <div class="row">
        {@render face()}
        {@render launch()}
        <span class="sep" data-k="g1"></span>
        {@render apps()}
        <span class="sep" data-k="g2"></span>
        {@render cells()}
        {@render split()}
        {@render system()}
      </div>
    </div>
  {/if}
  {#if drag?.moved}
    {@const src = icon(drag.key)}
    <div class="ghost" class:off={drag.off} bind:this={ghost} aria-hidden="true" style:--b={tight && `${tight}px`} style:--ic={tight && `${Math.round(tight * 0.72)}px`} style:left="{drag.box.left}px" style:top="{drag.box.top}px" style:transform="translate({drag.dx}px, {drag.dy}px) scale(1.12)">
      {#if src}<img src={src} alt="" />{:else}<b>{pinLetter(items.find(i => i.key === drag?.key)?.name ?? '')}</b>{/if}
    </div>
  {/if}
</nav>

<style>
  :global(html),
  :global(body) {
    background: transparent !important;
    overflow: hidden;
    margin: 0;
    user-select: none;
  }
  /* Ölçüler (eskiz: secilen-dock-widget-ada.html): küçük 48 px, büyük 76 px. Yüzen görünümlerde pencere 12 px daha
     yüksek (appbar.rs DOCK_GAP): dock ekranın altından bu kadar yukarıda durur. */
  .dk {
    --h: 48px;
    --r: 16px;
    --pad: 6px;
    --gap: 4px;
    --b: 36px;
    --ic: 25px;
    position: fixed;
    inset: 0;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    gap: 10px;
    color: var(--text);
    /* Çıkış: hızlı başlar, yumuşak oturur. Boşta hiçbir şey canlanmaz (kural 2). */
    transition: transform 240ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .dk.large {
    --h: 76px;
    --r: 25px;
    --pad: 11px;
    --gap: 7px;
    --b: 50px;
    --ic: 36px;
  }
  /* Çekilirken ya da çıkmadan önce: şeridin altına kayar. İniş (D5b) çıkıştan yavaş; Rust pencereyi bu süre bitince
     şeride indirir (tuck.rs SLIDE_MS). */
  .dk.away {
    transform: translateY(calc(var(--h) + 20px));
    transition: transform 320ms cubic-bezier(0.4, 0, 0.2, 1);
  }
  .dk.instant {
    transition: none;
  }
  /* Köşeler: yan parçalar ekranın köşelerinde, uygulamalar tam ortada. Bir yan ortaya değerse ızgara ortayı öbür yana
     iter (ölçüler corners.ts `EDGE`, `APART`). */
  .dk.corners {
    display: grid;
    grid-template-columns: minmax(max-content, 1fr) auto minmax(max-content, 1fr);
    align-content: start;
    gap: 12px;
    padding: 0 12px;
  }
  .corners > [data-k='bar-l'] {
    justify-self: start;
  }
  .corners > [data-k='bar-r'] {
    justify-self: end;
  }
  .bar {
    position: relative;
    flex: none;
    height: var(--h);
  }
  /* Zemin iki yarım: genişlik değişince yarımlar kayar, köşeler bozulmaz (flip.ts). Düz ve opak; kenar temadan. */
  .bar > i {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 76%;
    background: var(--island);
    border: 1px solid var(--dock-line);
  }
  .bar > .l {
    left: 0;
    border-right: 0;
    border-radius: var(--r) 0 0 var(--r);
  }
  .bar > .r {
    right: 0;
    border-left: 0;
    border-radius: 0 var(--r) var(--r) 0;
  }
  .row {
    position: relative;
    display: flex;
    align-items: center;
    height: 100%;
    padding: 0 var(--pad);
    gap: var(--gap);
  }
  /* Çubuk (D5): Windows görev çubuğu gibi soldan sağa düz bant; Zody solda, uygulamalar ortada, saat sağda. */
  .dk.band > .bar {
    width: 100%;
  }
  .dk.band > .bar > i {
    width: 100%;
    border-width: 1px 0 0;
    border-radius: 0;
  }
  .dk.band > .bar > .r {
    display: none;
  }
  .dk.band .apps {
    flex: 1;
    justify-content: center;
  }
  .zt {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    max-width: 190px;
    font: 600 12px/1.2 'Segoe UI Variable Text', 'Segoe UI', sans-serif;
    text-align: left;
  }
  .zt small {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 500;
    font-size: 10.5px;
    color: var(--text-3);
  }
  .zody[data-state='approval'] .zt small,
  .zody[data-state='error'] .zt small {
    color: var(--zody-tone);
  }
  .edge {
    position: fixed;
    /* Pencere tam boyda kalır, Rust yalnız en alttaki 2 px'i açar (appbar.rs): dayanma alanı da orada. */
    inset: auto 0 0;
    height: 4px;
    z-index: 2;
    /* Tamamen saydam alan fareyi kaçırabilir: neredeyse görünmez bir zemin. */
    background: rgba(0, 0, 0, 0.01);
  }
  .btn,
  .app,
  .zody,
  .clock,
  .t {
    position: relative;
    isolation: isolate;
    flex: none;
  }
  .btn,
  .app {
    width: var(--b);
    height: var(--b);
    display: grid;
    place-items: center;
    border-radius: calc(var(--b) * 0.3);
    color: var(--text-2);
    touch-action: none;
  }
  .btn:hover,
  .t:hover {
    color: var(--text);
  }
  /* Üstüne gelme vurgusu (D7): renk geçişi yerine hazır katmanın opaklığı (kural 2). */
  .btn::after,
  .app::after,
  .zody::after,
  .clock::after,
  .t::after {
    content: '';
    position: absolute;
    inset: 0;
    z-index: -1;
    border-radius: inherit;
    background: var(--surface-2);
    opacity: 0;
    transition: opacity 140ms ease;
    pointer-events: none;
  }
  .btn:hover::after,
  .app:hover::after,
  .zody:hover::after,
  .zody.held::after,
  .clock:hover::after,
  .t:hover::after {
    opacity: 1;
  }
  .btn svg {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.9;
    stroke-linecap: round;
    stroke-linejoin: round;
    transition: transform 140ms var(--ease);
  }
  .large .btn svg {
    width: 22px;
    height: 22px;
  }
  .btn:active svg,
  .zody:active .face {
    transform: scale(0.92);
  }
  /* Zody modülü (D7): yüz. Boşta animasyon yok. */
  .zody {
    height: var(--b);
    min-width: var(--b);
    padding: 0 4px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    border-radius: calc(var(--b) * 0.3);
    color: var(--text);
    --zody-tone: var(--text-2);
  }
  .zody[data-state='working'] {
    --zody-tone: var(--st-working);
  }
  .zody[data-state='approval'] {
    --zody-tone: var(--st-approval);
  }
  .zody[data-state='done'] {
    --zody-tone: var(--st-done);
  }
  .zody[data-state='error'] {
    --zody-tone: var(--st-error);
  }
  .face {
    display: block;
    transition: transform 140ms var(--ease);
  }
  .apps {
    min-width: 40px;
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .empty {
    padding: 0 8px;
    color: var(--text-3);
    font-size: 11.5px;
    white-space: nowrap;
  }
  .app img,
  .app b,
  .ghost img,
  .ghost b {
    width: var(--ic);
    height: var(--ic);
    pointer-events: none;
    transition: transform 140ms var(--ease);
  }
  .app b,
  .ghost b {
    display: grid;
    place-items: center;
    border-radius: 28%;
    background: var(--surface-3);
    color: var(--text);
    font-size: calc(var(--ic) * 0.5);
  }
  .app:hover img,
  .app:hover b {
    transform: translateY(-2px);
  }
  .app:active img,
  .app:active b {
    transform: scale(0.92);
  }
  /* Sürüklerken diğer simgeler yer açar; sürüklenenin yerinde boşluk kalır, görüntüsü fareyi izler. */
  .sorting .app {
    transition: transform 200ms var(--ease);
  }
  .app.hold > *,
  .app.hold::after,
  .app.hold::before {
    opacity: 0 !important;
  }
  .ghost {
    position: absolute;
    z-index: 3;
    width: var(--b);
    height: var(--b);
    display: grid;
    place-items: center;
    pointer-events: none;
  }
  .ghost.off {
    opacity: 0.55;
  }
  /* Üç ada ve Köşeler: öndeki uygulama çizgi yerine vurgu renginde zeminle belli olur. */
  :is(.islands, .corners) .app::before {
    content: '';
    position: absolute;
    inset: 0;
    z-index: -1;
    border-radius: inherit;
    background: color-mix(in oklab, var(--island) 72%, var(--accent));
    opacity: 0;
    transition: opacity 160ms ease;
  }
  :is(.islands, .corners) .app.act::before {
    opacity: 1;
  }
  /* Dikkat isteyen uygulama: zemin birkaç kez belirip söner, sonra sabit kalır (yalnız opacity). */
  .app.flash::before {
    content: '';
    position: absolute;
    inset: 0;
    z-index: -1;
    border-radius: inherit;
    background: color-mix(in oklab, var(--island) 62%, var(--amber));
    opacity: 1;
    animation: flash 900ms ease-in-out 7 alternate;
  }
  @keyframes flash {
    from {
      opacity: 0.2;
    }
    to {
      opacity: 1;
    }
  }
  /* Çalışma işareti (D4d): açık uygulamada nokta, öndekinde uzun çizgi. Genişlik değişmez, scaleX değişir. */
  .run {
    position: absolute;
    bottom: -2px;
    left: 50%;
    width: 16px;
    height: 3px;
    margin-left: -8px;
    border-radius: 2px;
    background: var(--text-3);
    transform: scaleX(0.31);
    transition: transform 240ms var(--spring);
  }
  .run.on {
    transform: none;
    background: var(--accent);
  }
  .large .run {
    bottom: -3px;
  }
  :is(.islands, .corners) .run {
    bottom: 1px;
    width: 4px;
    height: 4px;
    margin-left: -2px;
    border-radius: 50%;
    transform: none;
  }
  :is(.islands, .corners) .run.on {
    opacity: 0;
  }
  /* Bildirim rozeti (D6): sağ üst köşe, yazı koyu; hareket etmez. */
  .badge {
    position: absolute;
    top: 0;
    right: 0;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border-radius: 8px;
    background: var(--red);
    color: var(--on-red);
    font-size: 10.5px;
    font-weight: 700;
    line-height: 16px;
    text-align: center;
    font-variant-numeric: tabular-nums;
    pointer-events: none;
  }
  /* Tepsi (D6): 16 px simge, 28 px dokunma alanı. */
  .tray {
    display: flex;
    align-items: center;
  }
  .t {
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    color: var(--text-2);
  }
  .large .t {
    width: 32px;
    height: 36px;
    border-radius: 11px;
  }
  .t.chev.open {
    background: var(--surface-3);
    color: var(--text);
  }
  .t img {
    width: 16px;
    height: 16px;
    pointer-events: none;
  }
  .large .t img {
    width: 18px;
    height: 18px;
  }
  .t b {
    font-size: 11px;
  }
  .t.chev svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.9;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .sep {
    flex: none;
    width: 1px;
    height: 24px;
    margin: 0 4px;
    background: var(--dock-line);
  }
  /* Masaüstünü göster: ince çizgi; basma alanı parçanın sağ kenarına kadar uzanır (çubukta ekranın kenarı). */
  .desk {
    position: relative;
    flex: none;
    align-self: stretch;
    width: 14px;
    margin-right: calc(-1 * var(--pad));
  }
  .desk::before {
    content: '';
    position: absolute;
    top: 50%;
    left: 4px;
    width: 3px;
    height: 20px;
    margin-top: -10px;
    border-radius: 2px;
    background: var(--text-3);
    opacity: 0.55;
    transition:
      opacity 140ms ease,
      transform 140ms var(--ease);
  }
  .large .desk {
    width: 17px;
  }
  .desk:hover::before {
    opacity: 1;
    transform: scaleY(1.5);
  }
  .desk:active::before {
    transform: scaleY(1.2);
  }
  .desk:focus-visible {
    outline: none;
  }
  .desk:focus-visible::before {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .clock {
    height: var(--b);
    padding: 0 9px;
    border-radius: 11px;
    font: 650 13.5px/1.2 'Segoe UI Variable Text', 'Segoe UI', sans-serif;
    text-align: right;
    white-space: nowrap;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .clock small {
    display: block;
    font-weight: 500;
    font-size: 11px;
    color: var(--text-3);
  }
  .large .clock {
    font-size: 18px;
  }
  .large .clock small {
    font-size: 12px;
  }
  .cell {
    position: relative;
    flex: none;
  }
  .cell.editing {
    cursor: grab;
    touch-action: none;
  }
  .cell.editing .in {
    pointer-events: none;
  }
  .cell.editing::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: 11px;
    box-shadow: inset 0 0 0 1.5px color-mix(in oklab, var(--accent) 60%, transparent);
    pointer-events: none;
  }
  .large .cell.editing::after {
    border-radius: 16.7px;
  }
  .cell.editing.sel::after {
    box-shadow: inset 0 0 0 2.5px var(--accent);
  }
  /* "Gerekince" görünen ve şu an koşulu sağlanmayan: düzenlerken soluk. */
  .cell.idle .in {
    opacity: 0.45;
  }
  .cell.held {
    z-index: 2;
    cursor: grabbing;
  }
  /* Düzenleme düğmeleri karonun köşelerinde, dock'un içinde kalır (pencere bölgesi kesmesin). */
  .mini {
    position: absolute;
    z-index: 1;
    top: -5px;
    width: 20px;
    height: 20px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--island);
    box-shadow: 0 0 0 1px var(--dock-line);
    color: var(--text);
  }
  .mini.x {
    right: -4px;
  }
  .mini:hover {
    background: var(--accent);
    color: var(--on-accent);
  }
  .mini svg {
    width: 12px;
    height: 12px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .edit {
    flex: none;
    height: 36px;
    min-width: 36px;
    border-radius: 18px;
    background: var(--surface-3);
    color: var(--text);
    padding: 0 13px;
    font: 600 12.5px/1 'Segoe UI Variable Text', 'Segoe UI', sans-serif;
  }
  .edit.done {
    background: var(--accent);
    color: var(--on-accent);
  }
  /* Hareket Kapalı (Ayarlar) ya da Windows animasyonları kapalı. */
  .still,
  .still :global(*),
  .still :global(*)::before,
  .still :global(*)::after {
    transition: none !important;
    animation: none !important;
  }
  @media (prefers-reduced-motion: reduce) {
    .dk,
    .dk.away,
    .dk :is(svg, img, b, .face, .run, .app),
    .desk::before {
      transition: none;
    }
    .app.flash::before {
      animation: none;
    }
  }
</style>
