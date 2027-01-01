<script lang="ts">
  // Başlat menüsü (src-tauri/src/start; design/baslat-menusu/baslat-menusu-2.html, karolar baslat-widget.html): iki görünümün çerçevesi, arama
  // kutusu, sekmeler, klavye ve açılış hareketi. Yazılan yalnız Enter'la
  // seçilen işe gider, kapanınca silinir. Kapalıyken içerik çizilmez, veri okunmaz, zamanlayıcı çalışmaz.
  // Açılışta ilk karenin ve odağın bildirilmesi yalnız ölçüm içindir (kayıt açık değilse Rust bir şey yazmaz).
  import { onMount, tick, untrack } from 'svelte';
  import { LEAVE, play } from '../dock/flip';
  import { copyText } from '../lib/calc';
  import { soon } from '../lib/quick';
  import { call, inTauri, on } from '../lib/ipc';
  import { motionLevel, osReducedMotion, type MotionLevel } from '../lib/motion';
  import { TILE_SNOW } from '../dock/pixel-dock';
  import { pixelToneById } from '../lib/pixel';
  import { providePixel } from '../lib/pixel-look';
  import { applyTheme, themeOf } from '../lib/theme';
  import { closedTabs } from '../lib/parts';
  import type { Settings } from '../lib/types';
  import AppMenu from './AppMenu.svelte';
  import AppPick from './AppPick.svelte';
  import AppsTab from './AppsTab.svelte';
  import AskView from './AskView.svelte';
  import FilesTab from './FilesTab.svelte';
  import HomeTab from './HomeTab.svelte';
  import PowerMenu from './PowerMenu.svelte';
  import ProjectsTab from './ProjectsTab.svelte';
  import SearchView from './SearchView.svelte';
  import StartIcon from './StartIcon.svelte';
  import StartSnow from './StartSnow.svelte';
  import StartTabs from './StartTabs.svelte';
  import WidgetBody from './WidgetBody.svelte';
  import WidgetZone from './WidgetZone.svelte';
  import { Board } from './board.svelte';
  import { ask, dropFiles, needApps, needFiles, onIsland, openApp, openFile, openFolder, openProject, openProjectFolder, openSettings, openUrl, openWindows, needWindows, power, readChanges, readWork, release, revealApp, savePins, saveProject, saveWidgets, sd, searchWeb, WINDOWS_HOME, watch, watchAsk, watchLoad, windowsList } from './data.svelte';
  import { aiOn, feedsOf, MAX_PINS, neighbour, PROJECT_APPS, projectList, searchRows, togglePin, type Arrow, type Feeds, type FolderId, type MenuItem, type Pin, type ProjectApps, type RecentFile, type Row, type StartApp } from './model';
  import { paintGround, type GroundSize } from './pixel-start';
  import { nameOf, neededFeeds, type WidgetId, type ZoneId } from './widgets';
  import { readShot, startTabs, stepTab, type StartTab, type StartView } from './view';

  /** Odağa bu kadar sonra bakılır (ms); açılırken gelen kısa odak kaybı da bu süre boyunca kapatmaz. */
  const SETTLE_MS = 300;
  const OPEN_MS = 460;
  /** Rust pencereyi bundan biraz sonra gizler (start/mod.rs LEAVE). */
  const CLOSE_MS = 200;
  /** Cam örneği bu sürede gelmezse açılış beklemez, örnek gelince çizilir. */
  const SHOT_WAIT_MS = 60;
  /** Piksel zemini kapanıştan bu kadar sonra bırakılır (start/mod.rs belleği 90 sn'de kısar). */
  const GROUND_KEEP_MS = 60_000;
  /** Açılış yayı: en çok %2,5 taşar (place.rs HEAD bu payı ayırır). */
  const RISE = 'linear(0, 0.37 12%, 0.8 25%, 1.01 38%, 1.025 48%, 1.01 62%, 0.999 76%, 1)';

  let settings = $state<Settings>();
  let view = $state<StartView | null>(null);
  /** İçerik çizili (kapanış hareketi bitince kalkar). */
  let live = $state(false);
  /** İlk karesi çizilmiş açılışın sırası; 0: kapalı ya da daha çizilmedi. Okuma ve ölçüm açılışı bekletmesin. */
  let drawn = $state(0);
  let glassy = $state(false);
  let tab = $state<StartTab>('home');
  let query = $state('');
  let motion = $state<MotionLevel>('full');
  let box = $state<HTMLInputElement>();
  let card = $state<HTMLElement>();
  let body = $state<HTMLElement>();
  let canvas = $state<HTMLCanvasElement>();
  /** Zody'ye sor hâli (Tab). */
  let asking = $state(false);
  let sel = $state(0);
  let pins = $state<Pin[]>([]);
  let sets = $state<ProjectApps[]>([]);
  /** Projeye uygulama seçiliyor: ilk hâli (sıra oynamasın) ve şimdiki seçim. Çıkınca kaydedilir. */
  let picking = $state<{ project: string; first: string[]; ids: string[] } | null>(null);
  let menu = $state<{ at: { x: number; y: number }; name: string; items: MenuItem[] } | null>(null);
  let powerOpen = $state(false);
  let armed = false;
  let turn = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let moving: Animation | null = null;

  const tabs = $derived(startTabs(settings));
  const here = $derived(tabs.find(t => t.id === tab) ?? tabs[0]!);
  const look = $derived(view?.look ?? 'island');
  const ai = $derived(aiOn(settings));
  /** Açık modüller. */
  const mods = $derived(feedsOf(settings));
  // Piksel teması: aynı menü, kare çizimle (pixel-start.ts, pixel-start.css).
  const pixel = $derived(themeOf(settings?.appearance.layout ?? 'tabs').tone !== null);
  const tone = $derived(pixelToneById(settings?.appearance.pixelTone));
  const snowy = $derived(pixel && tone.effect === 'snow');
  providePixel({
    get on() {
      return pixel;
    },
    get tone() {
      return tone;
    },
  });
  let ground = $state<HTMLCanvasElement>();
  /** Kartın ekranda görünen boyu; açılışta ölçülür. */
  let size = $state.raw<GroundSize | null>(null);
  /** Açılış hareketi bitti: kar yağabilir. */
  let settled = $state(false);
  let painted = '';
  let dropTimer: ReturnType<typeof setTimeout> | undefined;
  // Zemin renk ve boy başına bir kez, ilk kareden sonra çizilir; o ana kadar düz renk görünür. Sonraki açılışlarda hazırdır.
  $effect(() => {
    if (!pixel) dropGround();
    else if (drawn && ground && size) {
      const key = [tone.id, size.look, size.w, size.h, devicePixelRatio].join(' ');
      if (key === painted) return;
      painted = key;
      paintGround(ground, tone, size);
    }
  });
  function dropGround() {
    painted = '';
    if (ground) ground.width = ground.height = 0;
  }

  const board = new Board({ look: () => look, on: () => mods, motion: () => motion, root: () => card, say: note => (sd.note = note), save: saveWidgets });
  /** Okunacak veri: modülü açık ve widget'ı alanda olanlar. */
  const feedKey = $derived(JSON.stringify(neededFeeds(mods, board.ids)));
  const feeds = $derived(JSON.parse(feedKey) as Feeds);
  const pinned = $derived(pins.map(p => p.id));
  const EXAMPLES = ['Bugün ne var?', '10 dk sayaç', 'Yapılacaklara süt al ekle'];
  /** Satır sayısı kartın boyuna göre (son satırlar tarayıcı ve Zody). */
  const projects = $derived(live && feeds.ai ? projectList(sd.agents, sets, sd.now) : []);
  const rows = $derived(asking || picking ? [] : searchRows(query, sd.apps ?? [], { max: look === 'band' ? 5 : 8, ai, files: sd.files ?? [], projects, windows: windowsList(), now: sd.now }));
  $effect(() => {
    if (query.trim() && !asking && !picking) void needWindows();
  });
  const searching = $derived(!picking && (asking || !!query.trim()));

  // Veri yalnız menü açıkken, açık modüller ve alandaki widget'lar için akar.
  $effect(() => {
    if (!live) return;
    const now = feeds;
    return untrack(() => watch(now));
  });

  // Dosya okuyan ve ölçüm yapan karolar: açılış başına bir kez, ilk kareden sonra. Kapanınca durur; karo kalkınca ya da
  // modülü kapanınca sayısı da unutulur. Yerleşimdeki başka değişiklik yeniden okutmaz.
  const workOn = $derived(feeds.usage);
  const gitOn = $derived(feeds.git);
  const measuring = $derived(!!drawn && feeds.system);
  $effect(() => {
    if (!workOn) {
      if (inTauri) sd.work = null;
    } else if (drawn) return untrack(readWork);
  });
  $effect(() => {
    if (!gitOn) {
      if (inTauri) sd.changes = null;
    } else if (drawn) return untrack(readChanges);
  });
  $effect(() => {
    if (measuring) return untrack(watchLoad);
  });

  $effect(() => {
    void [query, asking];
    sel = 0;
    sd.note = '';
  });

  function theme(s: Settings | undefined) {
    if (!s) return;
    settings = s;
    sd.closedTabs = closedTabs(s);
    pins = s.start?.pins ?? [];
    sets = s.start?.projects ?? [];
    board.saved = s.start?.widgets;
    sd.memo = s.clock?.note ?? '';
    if (s.start?.enabled && !s.start.pins) void call('start_pins_seed');
    applyTheme(s.appearance.theme, s.appearance.surface, s.appearance.layout, s.appearance.pixelTone);
    motion = motionLevel(s.island, osReducedMotion());
  }

  async function paint() {
    const shot = readShot(await call<ArrayBuffer>('start_shot'));
    if (!shot || !canvas) return;
    canvas.width = shot.w;
    canvas.height = shot.h;
    canvas.getContext('2d')?.putImageData(new ImageData(shot.rgba, shot.w, shot.h), 0, 0);
    glassy = true;
  }

  async function open(next: StartView | null | undefined) {
    if (!next) return;
    const mine = ++turn;
    drawn = 0;
    clearTimeout(timer);
    armed = false;
    reset();
    dropFiles();
    clearTimeout(dropTimer);
    settled = false;
    tab = 'home';
    view = next;
    live = true;
    if (!next.glass) glassy = false;
    await tick();
    box?.focus({ preventScroll: true });
    if (next.shot) await Promise.race([paint(), new Promise(done => setTimeout(done, SHOT_WAIT_MS))]);
    if (mine !== turn || !card) return;
    // Kenara bitişik kart 24 px aşağı taşar (--tuck), zemin görünen boya göredir.
    if (pixel) size = { look: next.look, w: card.offsetWidth, h: card.offsetHeight - (parseFloat(getComputedStyle(card).getPropertyValue('--tuck')) || 0) };
    moving?.cancel();
    // Yüzen kart Dock'un üstünde belirir; kenara bitişik olan kenarın arkasından çıkar.
    const from = next.floating ? 'translateY(36px) scale(0.97)' : `translateY(${motion === 'full' ? '100%' : '24px'})`;
    card.style.opacity = '1';
    moving = play(card, [{ transform: from, opacity: next.floating ? 0 : 0.4 }, { opacity: 1, offset: 0.3 }, { transform: 'none', opacity: 1 }], OPEN_MS, motion, { easing: motion === 'full' ? RISE : undefined });
    void moving.finished.then(() => mine === turn && (settled = true), () => {});
    card.querySelectorAll('[data-rise]').forEach((el, i) => {
      play(el, [{ transform: 'translateY(14px)', opacity: 0 }, { transform: 'none', opacity: 1 }], 300, motion, { delay: 70 + i * 28 });
    });
    // İkinci çağrı ilk karenin çizildiği ana denk gelir.
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        void call('start_frame');
        if (mine === turn) drawn = mine;
        // Liste arka planda okunur; yazmaya başlanınca hazır olur.
        if (mine === turn) void needApps().then(() => {
          if (mine === turn) void needFiles();
        });
      }),
    );
    timer = setTimeout(() => {
      armed = true;
      void call('start_focus', { focused: document.hasFocus() && document.activeElement === box });

    }, SETTLE_MS);
  }

  async function closed() {
    const mine = ++turn;
    drawn = 0;
    settled = false;
    clearTimeout(timer);
    clearTimeout(dropTimer);
    dropTimer = setTimeout(dropGround, GROUND_KEEP_MS);
    armed = false;
    if (!card || !view) return;
    const to = view.floating ? 'translateY(16px) scale(0.98)' : `translateY(${motion === 'full' ? '100%' : '24px'})`;
    const now = getComputedStyle(card);
    const start = { transform: now.transform, opacity: now.opacity };
    moving?.cancel();
    card.style.opacity = '0';
    moving = play(card, [start, { transform: to, opacity: 0 }], CLOSE_MS, motion, { easing: LEAVE });
    // Pencere gizlenince hareket durur ve hiç bitmeyebilir; süre dolunca yine de temizlenir.
    await Promise.race([moving.finished.catch(() => {}), new Promise(done => setTimeout(done, CLOSE_MS + 50))]);
    if (mine !== turn) return;
    live = false;
    reset();
    release(pinned);
  }

  function reset() {
    if (picking) void keep(picking);
    if (board.editing) void board.done();
    picking = null;
    query = '';
    asking = false;
    menu = null;
    powerOpen = false;
  }

  /** Widget'ları düzenle: uygulamaların yerine widget listesi gelir. */
  function editWidgets() {
    if (tab !== 'home' || searching) pick('home');
    board.edit();
    void tick().then(() => board.focus(board.selected ?? undefined));
  }

  function doneEditing() {
    void board.done();
    void tick().then(() => box?.focus({ preventScroll: true }));
  }

  function widgetMenu(e: MouseEvent, id?: WidgetId) {
    showMenu(e, id ? nameOf(id) : 'Widget alanı', [
      { name: 'Widget’ları düzenle', run: editWidgets },
      ...(id ? [{ name: 'Bu widget’ı kaldır', run: () => board.remove(id) }] : []),
    ]);
  }

  /** Seçim ekranından çıkınca yazılır; kaydedilemezse eskisi kalır. */
  async function keep({ project, first, ids }: { project: string; first: string[]; ids: string[] }) {
    if (first.join('\n') === ids.join('\n')) return;
    const old = sets;
    const known = [...(sd.apps ?? []), ...(old.find(s => s.project === project)?.apps ?? [])];
    const apps = ids.flatMap(id => known.find(a => a.id === id) ?? []).map(({ id, name }) => ({ id, name }));
    sets = old.some(s => s.project === project) ? old.map(s => (s.project === project ? { project, apps } : s)).filter(s => s.apps.length) : [...old, { project, apps }];
    if (!(await saveProject(project, ids))) sets = old;
  }

  async function choose(project: string) {
    if (here.id !== 'projects') pick('projects');
    query = '';
    const mine = turn;
    await needApps();
    if (mine !== turn) return;
    // Kaldırılmış uygulama listede görünmez, yer de tutmasın.
    const first = (sets.find(s => s.project === project)?.apps ?? []).map(a => a.id).filter(id => !sd.apps?.length || sd.apps.some(a => a.id === id));
    picking = { project, first, ids: first };
    box?.focus({ preventScroll: true });
  }

  function toggle(id: string) {
    if (!picking) return;
    const next = togglePin(picking.ids, id, PROJECT_APPS);
    sd.note = next ? '' : `Bir projeyle en çok ${PROJECT_APPS} uygulama açılabilir.`;
    if (next) picking.ids = next;
  }

  function donePicking() {
    reset();
    box?.focus({ preventScroll: true });
  }

  function pick(next: StartTab, dir = Math.sign(tabs.findIndex(t => t.id === next) - tabs.findIndex(t => t.id === tab)) || 1) {
    reset();
    tab = next;
    box?.focus({ preventScroll: true });
    void tick().then(() => body && play(body, [{ transform: `translateX(${dir * 16}px)`, opacity: 0 }, { transform: 'none', opacity: 1 }], 230, motion));
  }

  function swap(on = !asking) {
    asking = on && ai;
    box?.focus({ preventScroll: true });
  }

  function say(text: string) {
    if (!text.trim() || sd.chat?.busy) return;
    asking = true;
    query = '';
    void ask(text.trim());
    box?.focus({ preventScroll: true });
  }

  /** Enter: liste daha gelmediyse beklenir, yoksa hızlı yazılan uygulama adı tarayıcıda aranırdı. */
  async function enter() {
    const [mine, text] = [turn, query];
    await needApps();
    await tick();
    // Yalnız tarayıcı kaldıysa Windows ayarları kısaca beklenir: hızlı yazılan ayar adı da tarayıcıda aranmasın.
    if (sel === 0 && rows[0]?.kind === 'web') {
      await soon(needWindows());
      await tick();
    }
    const row = rows[sel];
    if (row && mine === turn && text === query) void run(row);
  }

  async function run(row: Row) {
    if (row.kind === 'app') void openApp(row.id);
    else if (row.kind === 'file') void openFile(row.id);
    else if (row.kind === 'project') void (row.project?.apps.length ? openProject(row.id) : choose(row.id));
    else if (row.kind === 'setting') openSettings(row.id);
    else if (row.kind === 'winset') void openWindows(row.id);
    else if (row.kind === 'url') void openUrl(row.id);
    else if (row.kind === 'web') void searchWeb(row.id);
    else if (row.kind === 'zody') say(row.id);
    else {
      try {
        await navigator.clipboard.writeText(copyText(Number(row.id)));
        void call('start_close', { restore: true });
      } catch {
        sd.note = 'Panoya kopyalanamadı.';
      }
    }
  }

  /** Sıra hemen görünür; Rust kaydedince ayar olayıyla kesinleşir, olmazsa eskisine döner. */
  async function order(ids: string[], added?: Pin) {
    const old = pins;
    pins = ids.flatMap(id => old.find(p => p.id === id) ?? (added?.id === id ? added : []));
    if (!(await savePins(ids))) pins = old;
  }

  function pin(app: Pin) {
    const next = togglePin(pinned, app.id);
    if (next) void order(next, { id: app.id, name: app.name });
    else sd.note = `En çok ${MAX_PINS} uygulama sabitlenebilir.`;
  }

  function showMenu(e: MouseEvent, name: string, items: MenuItem[]) {
    e.preventDefault();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const key = !e.clientX && !e.clientY;
    menu = { at: key ? { x: r.left + 20, y: r.top + 20 } : { x: e.clientX, y: e.clientY }, name, items };
  }

  function openMenu(e: MouseEvent, app: Pin | StartApp) {
    const items = (): MenuItem[] => {
      const known = 'admin' in app ? app : sd.apps?.find(a => a.id === app.id);
      return [
        { name: 'Aç', run: () => void openApp(app.id) },
        ...(known?.admin ? [{ name: 'Yönetici olarak aç', run: () => void openApp(app.id, true) }] : []),
        ...(known?.place ? [{ name: 'Dosya konumunu aç', run: () => void revealApp(app.id) }] : []),
        { name: pinned.includes(app.id) ? 'Başlattan kaldır' : 'Başlata sabitle', run: () => pin(app) },
      ];
    };
    showMenu(e, app.name, items());
    // Menü açılır açılmaz sabite sağ tıklandı, uygulama listesi daha okunmadı: gelince seçenekler tamamlanır.
    if (sd.apps) return;
    const shown = menu;
    void needApps().then(() => {
      if (menu && menu === shown) menu.items = items();
    });
  }

  function fileMenu(e: MouseEvent, file: RecentFile) {
    showMenu(e, file.name, [
      { name: 'Aç', run: () => void openFile(file.id) },
      { name: 'Klasörde göster', run: () => void openFile(file.id, true) },
    ]);
  }

  function folderMenu(e: MouseEvent, folder: { id: FolderId; name: string }) {
    showMenu(e, folder.name, [
      { name: 'Aç', run: () => void openFolder(folder.id) },
      { name: 'Klasörde göster', run: () => void openFolder(folder.id, true) },
    ]);
  }

  /** Ok tuşlarıyla kutudan içeriğe, içerikte öğeden öğeye; en üstten yukarı kutuya döner. */
  function walk(key: Arrow): void {
    const list = [...(body?.querySelectorAll<HTMLElement>('[data-nav]') ?? [])].filter(el => el.offsetWidth);
    if (document.activeElement === box) return list[0]?.focus();
    const spots = list.map(el => el.getBoundingClientRect()).map(r => ({ x: r.left + r.width / 2, y: r.top + r.height / 2 }));
    const to = list[neighbour(spots, list.indexOf(document.activeElement as HTMLElement), key)];
    if (to) to.focus();
    else if (key === 'ArrowUp') box?.focus();
  }

  function onkeydown(e: KeyboardEvent) {
    if (!live || e.isComposing) return;
    if (board.editing) {
      if (e.key !== 'Escape') return;
      e.preventDefault();
      // Sürüklerken Esc yalnız sürüklemeyi bırakır; menü açık kalır.
      if (!board.up(true)) doneEditing();
      return;
    }
    // Not karosunda yazılıyor: tuşlar onundur, Esc arama kutusuna döner.
    if (document.activeElement?.hasAttribute('data-note')) {
      if (e.key !== 'Escape') return;
      e.preventDefault();
      return box?.focus({ preventScroll: true });
    }
    const typing = document.activeElement === box;
    if (e.key === 'Escape') {
      e.preventDefault();
      if (query) query = '';
      else if (picking) donePicking();
      else if (asking) swap(false);
      else void call('start_close', { restore: true });
      box?.focus({ preventScroll: true });
      return;
    }
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.key === 'Tab' && !e.shiftKey && typing && ai && !picking) {
      e.preventDefault();
      return swap();
    }
    const arrow = /^Arrow(Up|Down|Left|Right)$/.test(e.key);
    if (searching && typing) {
      const count = asking ? (sd.chat ? 0 : EXAMPLES.length) : rows.length;
      if (count && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
        e.preventDefault();
        sel = (sel + (e.key === 'ArrowDown' ? 1 : count - 1)) % count;
      } else if (e.key === 'Enter' && !e.repeat) {
        e.preventDefault();
        if (asking) say(query.trim() || (sd.chat ? '' : EXAMPLES[sel]!));
        else void enter();
      }
      return;
    }
    if (picking && typing) {
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        walk('ArrowDown');
      } else if (e.key === 'Enter' && !e.repeat && query.trim()) {
        e.preventDefault();
        body?.querySelector<HTMLElement>('[data-nav]')?.click();
      }
      return;
    }
    if (arrow && !e.shiftKey && !searching) {
      const flat = e.key === 'ArrowLeft' || e.key === 'ArrowRight';
      e.preventDefault();
      if (!typing || !flat) return walk(e.key as Arrow);
      const dir = e.key === 'ArrowRight' ? 1 : -1;
      return pick(stepTab(tabs, here.id, dir, true), dir);
    }
    // Öğelerin üstündeyken yazmaya başlanırsa harf arama kutusuna düşer.
    if (!typing && e.key.length === 1 && e.key !== ' ') box?.focus({ preventScroll: true });
  }

  onMount(() => {
    const loaded = call<Settings>('get_settings').then(theme);
    const stops = [on<Settings>('settings://changed', theme), on<StartView>('start://open', v => void open(v)), on('start://close', () => void closed()), watchAsk()];
    // İlk kurulum: pencere açılış olayından sonra yüklenir, kendisi açılır.
    if (inTauri) void loaded.then(async () => turn === 0 && open(await call<StartView | null>('start_view')));
    if (import.meta.env.DEV && !inTauri) void import('./preview').then(p => (theme(p.settings), p.fill(sd), open(p.view(location.search))));
    return () => {
      clearTimeout(timer);
      clearTimeout(dropTimer);
      stops.forEach(stop => stop());
    };
  });
</script>

<svelte:document oncontextmenu={e => e.target !== box && e.preventDefault()} />
<svelte:window {onkeydown} onpointermove={e => void board.move(e)} onpointerup={() => board.up()} onpointercancel={() => board.up(true)} onblur={() => armed && void call('start_close', { restore: false })} />

{#snippet side(zone: ZoneId)}
  {#if board.editing || board.zones[zone]?.length || !board.hidden}<aside class={zone} data-rise><WidgetZone {zone} {board} {feeds} onask={() => swap(true)} onmenu={widgetMenu} /></aside>{/if}
{/snippet}

<div
  class="card {look}"
  class:less-motion={motion === 'less'}
  class:reduce-motion={motion === 'off'}
  class:floating={view?.floating}
  class:glass={glassy}
  class:px-start={pixel}
  class:colors={pixel && tone.colorTabs}
  class:snowy
  data-tone={pixel ? tone.id : undefined}
  bind:this={card}
  role="dialog"
  aria-label="Başlat menüsü"
  style:--head="{view?.head ?? 0}px"
  style:--side="{view?.side ?? 0}px"
  style:--foot="{view?.foot ?? 0}px"
  style:--dock="{view?.dock ?? 0}px"
  style:--px-cap-l={snowy ? TILE_SNOW[0] : null}
  style:--px-cap-r={snowy ? TILE_SNOW[1] : null}
>
  <div class="ground" aria-hidden="true"><canvas bind:this={canvas}></canvas>{#if pixel}<canvas class="px-ground" bind:this={ground}></canvas>{#if snowy && live && size}<StartSnow {size} run={settled && motion === 'full'} />{/if}{/if}</div>
  {#if live && view}
    {#if view.look === 'band'}{@render side('left')}{/if}
    <div class="mid">
      {#if board.editing}
        <div class="find"><h2>Widget’ları düzenle</h2><button class="s-btn" onclick={() => board.restore()}>Varsayılana dön</button><button class="s-btn main" onclick={doneEditing}>Bitti</button></div>
      {:else}
      <label class="find" data-rise>
        <StartIcon name={asking ? 'projects' : 'search'} size={20} />
        <input
          bind:this={box}
          bind:value={query}
          maxlength={asking ? 500 : 200}
          spellcheck="false"
          autocomplete="off"
          placeholder={picking ? `${picking.project} ile açılacak uygulamayı ara` : asking ? 'Zody’ye sor' : 'Uygulama, dosya ya da ayar ara'}
          aria-label={picking ? 'Uygulama ara' : asking ? 'Zody’ye sor' : 'Ara'}
          aria-controls={rows.length ? 'start-rows' : undefined}
          aria-activedescendant={rows.length ? `start-row-${sel}` : undefined}
        />
        {#if picking}<button class="swap" tabindex="-1" onclick={e => (e.preventDefault(), donePicking())}>Bitti</button>
        {:else if ai}<button class="swap" tabindex="-1" onclick={e => (e.preventDefault(), swap())}>{asking ? 'Aramaya dön' : 'Tab: Zody’ye sor'}</button>{/if}
      </label>
      {/if}
      <div class="body" data-rise>
        <div class="tab" bind:this={body}>
          {#if picking}
            <AppPick {look} {query} first={picking.first} ids={picking.ids} ontoggle={toggle} />
          {:else if asking}
            <AskView examples={EXAMPLES} {sel} onsel={i => (sel = i)} onask={say} />
          {:else if rows.length}
            <SearchView {look} {rows} {sel} {pinned} onsel={i => (sel = i)} onrun={r => void run(r)} onadmin={a => void openApp(a.id, true)} onpin={pin} onmenu={(e, r) => (r.app ? openMenu(e, r.app) : r.file && fileMenu(e, r.file))} onreveal={f => void openFile(f.id, true)} onfolder={p => void openProjectFolder(p.name)} onchoose={p => void choose(p.name)} />
          {:else if here.id === 'home'}
            <HomeTab {look} {pins} {board} on={mods} {feeds} {motion} onorder={ids => void order(ids)} onmenu={openMenu} onask={() => swap(true)} onwidget={widgetMenu} onapps={() => pick('apps')} />
          {:else if here.id === 'apps'}
            <AppsTab {look} {motion} onmenu={openMenu} />
          {:else if here.id === 'files'}
            <FilesTab {look} onmenu={fileMenu} onfolder={folderMenu} />
          {:else}
            <ProjectsTab {look} {projects} onopen={name => void openProject(name)} onchoose={name => void choose(name)} onisland={sd.closedTabs.has('ai') ? undefined : () => void onIsland('ai')} />
          {/if}
        </div>
        {#if sd.note}<p class="note" role="status">{sd.note}</p>{/if}
      </div>
      <div class="foot" data-rise>
        {#if board.editing}<p class="hint">Sürükleyip sırala, basıp boyunu seç. Kapalı modüllerin widget’ı listede yok.</p>{:else}
        <StartTabs {tabs} current={searching ? null : here.id} {motion} onpick={t => pick(t)} onedit={here.id === 'home' && !searching ? editWidgets : undefined} onsettings={() => openSettings()} onwindows={() => void openWindows(WINDOWS_HOME)} power={powerOpen} onpower={() => (powerOpen = !powerOpen)} />
        {#if powerOpen}<PowerMenu {motion} dockOn={view.dockOn} hibernate={view.hibernate} onrun={id => void power(id)} onclose={() => ((powerOpen = false), box?.focus({ preventScroll: true }))} />{/if}
        {/if}
      </div>
    </div>
    {#if view.look === 'band'}{@render side('right')}{/if}
    {#if board.drag}
      {@const d = board.drag}
      <div class="ghost" bind:this={board.ghost} aria-hidden="true" inert style:width="{d.w}px" style:height="{d.h}px"><WidgetBody id={d.id} size={d.fresh ? 'S' : d.size} {feeds} onask={() => {}} /></div>
    {/if}
    {#if menu}
      {@const m = menu}
      <AppMenu at={m.at} name={m.name} items={m.items} {motion} onclose={() => ((menu = null), box?.focus({ preventScroll: true }))} />
    {/if}
  {/if}
</div>

<style>
  :global(html),
  :global(body.start-body) {
    height: 100%;
    background: transparent;
    overflow: hidden;
    user-select: none;
  }
  /* Kenara bitişik kart pencerenin altına `--tuck` kadar taşar: yay yukarı taşarken altında boşluk görünmez. */
  .card {
    --tuck: 24px;
    position: fixed;
    top: var(--head);
    left: var(--side);
    right: var(--side);
    bottom: calc(-1 * var(--tuck));
    padding: 12px 14px calc(10px + var(--tuck));
    border-radius: 24px 24px 0 0;
    display: flex;
    color: var(--text);
    opacity: 0;
    box-shadow:
      0 0 0 1px var(--wa-9),
      0 -2px 14px rgb(0 0 0 / 0.28);
  }
  .floating {
    --tuck: 0px;
    bottom: var(--foot);
    border-radius: 24px;
  }
  .band {
    border-radius: 0;
    gap: 26px;
    padding: 16px 26px calc(10px + var(--dock) + var(--tuck));
  }
  .glass {
    --line: rgb(255 255 255 / 0.1);
  }
  /* Zemin: düz ada rengi; camda ekranın bulanık örneği ve koyu yarı saydam örtü (yazı çok olduğu için Island.svelte .glass'takinden biraz koyu). */
  .ground {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    overflow: hidden;
    background: var(--island);
  }
  .ground canvas {
    display: none;
    width: 100%;
    height: 100%;
    transform: scale(1.08);
    filter: blur(16px) saturate(1.5);
  }
  .glass .ground {
    background: rgb(22 23 30);
  }
  .glass .ground canvas {
    display: block;
  }
  .glass .ground::after {
    content: '';
    position: absolute;
    inset: 0;
    background: rgb(10 11 16 / 0.66);
  }
  .mid {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .find {
    flex: none;
    height: 52px;
    margin-bottom: 12px;
    padding: 0 6px 0 10px;
    border-bottom: 1px solid var(--line);
    display: flex;
    align-items: center;
    gap: 13px;
    color: var(--text-2);
  }
  input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0;
    border: 0;
    outline: none;
    background: none;
    color: var(--text);
    font: inherit;
    font-size: 19px;
    letter-spacing: -0.01em;
  }
  input::placeholder {
    color: var(--text-3);
  }
  .glass input::placeholder {
    color: var(--text-2);
  }
  .swap {
    flex: none;
    height: 30px;
    padding: 0 12px;
    border-radius: 9px;
    background: var(--surface);
    color: var(--text-2);
    font-size: 12.5px;
    white-space: nowrap;
  }
  .swap:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .body {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .tab {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
  }
  .note {
    position: absolute;
    z-index: 3;
    left: 50%;
    bottom: 8px;
    transform: translateX(-50%);
    max-width: 90%;
    margin: 0;
    padding: 8px 14px;
    border-radius: 11px;
    background: #2a2c37;
    color: var(--text);
    font-size: 13px;
  }
  .foot {
    position: relative;
    flex: none;
  }
  .left,
  .right {
    position: relative;
    width: 270px;
    flex: none;
    display: flex;
  }
  h2 {
    margin: 0 auto 0 0;
    color: var(--text);
    font-size: 19px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  .hint {
    height: 36px;
    margin: 12px 0 0;
    color: var(--text-2);
    font-size: 12.5px;
    line-height: 36px;
    text-align: center;
  }
  .ghost {
    position: absolute;
    z-index: 7;
    left: 0;
    top: 0;
    padding: 13px 14px;
    border-radius: 16px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: #2a2c39;
    box-shadow:
      0 0 0 1.5px var(--accent),
      0 18px 44px rgb(0 0 0 / 0.5);
    transform: translate(-200vw, 0);
    transform-origin: 0 0;
    pointer-events: none;
  }
  @media (max-width: 1199px) {
    .right {
      display: none;
    }
  }
  @media (max-width: 959px) {
    .left {
      display: none;
    }
  }
</style>
