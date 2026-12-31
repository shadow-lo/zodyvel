<script lang="ts">
  // Widget'lar: yer (ya masaüstü ya kenardaki çentik), görünüm, ekran modeli. İki yerin listesi ve yerleşimi ayrıdır;
  // yalnız seçili yerin ayarları çizilir.
  // Masaüstünün yerleri iki yerden değişir: masaüstünde düzenleme kipi (Rust `widgets_edit`) ve buradaki ekran modeli
  // (ScreenMap). İkisi de aynı ayarı yazar, `settings://changed` ötekine hemen ulaştırır; yerleşim kuralları ortaktır
  // (widgets/layout.ts). Modül kapalıyken model çizilmez, ekranlar sorulmaz.
  import { onDestroy, tick } from 'svelte';
  import Icon from '../Icon.svelte';
  import ScreenMap, { screenName, type MapScreen, type NotchAt } from '../ScreenMap.svelte';
  import { call, inTauri, on } from '../../lib/ipc';
  import { motionLevel, osReducedMotion } from '../../lib/motion';
  import { data } from '../../lib/store.svelte';
  import type { DrawerKind, Features, WidgetLook, WidgetPlace } from '../../lib/types';
  import { isWidget, merge, resolve, SIZES, sizeName, toScreen, withSize, type Place, type SizeName } from '../../widgets/layout';
  import { NUB_HEIGHT } from '../../widgets/rail/layout';
  import { AI_FACES, closed, OPENS, opens, railPrefs, SYSTEM_FACES } from '../../widgets/rail/kinds';
  import { GAUGE_FACES, groups, ringOf, shut as shutGauge } from '../../widgets/gauges';
  import { GAUGE_WIDGETS, WIDGET_IDS, WIDGET_NAMES, type WidgetId } from '../../widgets/model';
  import { second } from '../../widgets/rail/ai';
  import { go, update } from '../state.svelte';

  const f = $derived(data.settings.features);
  const set = <K extends keyof Features>(key: K, value: Features[K]) => update(s => (s.features[key] = value));
  const toggleDrawer = (id: WidgetId, on: boolean) => set('drawerList', on ? [...f.drawerList, id] : f.drawerList.filter(w => w !== id));
  const edit = (target: 'desktop' | 'drawer') => void call('widgets_edit', { target, on: true });

  const LOOKS: { id: WidgetLook; name: string; note: string }[] = [
    { id: 'island', name: 'Sade', note: 'Nötr zemin, küçük renkli simge' },
    { id: 'black', name: 'Siyah', note: 'Siyah zemin, gri simge' },
    { id: 'color', name: 'Renkli', note: 'Her widget kendi renginde' },
  ];
  const STYLES: [Features['notchStyle'], string][] = [['slim', 'İnce'], ['shortcuts', 'Kısayollar']];
  const SIDES: [Features['notchSide'], string][] = [['left', 'Sol'], ['right', 'Sağ']];
  const PLACES: [boolean, string][] = [[true, 'Masaüstünde sabit'], [false, 'Kenardaki çentikte']];
  const desktop = $derived(f.widgetsDesktop);
  const notchOn = $derived(!desktop && f.widgetsEdge);
  /** Çentik seçilince kenar çentiği de açılır: kapalı kalmışsa widget'lara yalnız kısayolla ulaşılırdı. */
  function settleAt(onDesktop: boolean): void {
    if (onDesktop === desktop) return;
    message = '';
    void update(s => {
      s.features.widgetsDesktop = onDesktop;
      s.features.widgetsDrawer = !onDesktop;
      if (!onDesktop) s.features.widgetsEdge = true;
    });
  }

  // ── Çentikte ne açılır ──
  /** Şimdi açılan: seçilenin modülü sonradan kapatıldıysa widget'lar. */
  const kind = $derived(opens(data.settings));
  /** AI ya da bilgisayar rayı açılıyor: çentik kısa ve noktalı, biçim ayarı beklemede (Rust notch.rs). */
  const rail = $derived(kind !== 'widgets');
  /** Modülü kapalı görünümler tıklanamaz; nedeni altta yazar. */
  const shut = $derived(closed(data.settings.modules));
  const can = (id: DrawerKind) => f.widgets && !shut.some(s => s.id === id);
  const LIMITS = 'Claude limit kartları';
  /** Açılanın notu; şimdi görünmüyorsa nedeni ve açılacağı yer. */
  const opening = $derived.by((): { text: string; link?: string; open?: () => void } => {
    if (!f.widgets) return { text: "Çentik widget'larla birlikte kapalı." };
    if (desktop) return { text: "Widget'lar masaüstündeyken kenarda çentik olmaz. Görmek için bir üst satırda “Kenardaki çentikte”yi seç." };
    if (!f.widgetsEdge) return { text: 'Kenar çentiği kapalı. Aşağıdaki Çekmece bölümünden aç.' };
    if (kind === 'ai' && !f.planLimit) return { text: 'Hangi AI çalışıyor, hangisi bekliyor. Kalan limiti de görmek için aç:', link: LIMITS, open: () => go('ozellikler', LIMITS) };
    if (kind === 'ai') return { text: 'Hangi AI çalışıyor, hangisi bekliyor, limitinden ne kaldı. Tıklayınca penceresi öne gelir.' };
    if (kind === 'system') return { text: 'İşlemci, ekran kartı ve bellek; kullanımı ve sıcaklığı. Yalnız çentik açıkken ölçülür.' };
    return { text: 'Widget kartlarının çekmecesi.' };
  });

  // ── Ekran modeli ──
  let screens = $state.raw<MapScreen[]>([]);
  let picked = $state<WidgetId | null>(null);
  let message = $state('');
  let panel = $state<HTMLElement>();
  const glide = $derived(motionLevel(data.settings.island, osReducedMotion()) === 'full');

  $effect(() => {
    if (!f.widgets) return;
    if (!inTauri) {
      // Tarayıcı önizlemesi: `?iki` yanına %125 ölçekli ikinci ekranı koyar.
      const one = { id: '1', x: 0, y: 0, w: 1920, h: 1080, scale: 1, primary: true, top: 0, bottom: 1032 };
      screens = location.search.includes('iki') ? [one, { id: '2', x: 1920, y: 120, w: 1600, h: 900, scale: 1.25, primary: false, top: 0, bottom: 672 }] : [one];
      return;
    }
    const load = () => void call<MapScreen[]>('widgets_map').then(s => s && (screens = s));
    let later: ReturnType<typeof setTimeout> | undefined;
    // Dock açılınca ya da boyu değişince çentiğin alanı da değişir; şeridi yerleşsin diye biraz sonra sorulur.
    const dock = () => {
      clearTimeout(later);
      later = setTimeout(load, 600);
    };
    load();
    const stops = [on('widgets://map', load), on('dock://state', dock)];
    window.addEventListener('focus', load);
    return () => {
      clearTimeout(later);
      stops.forEach(stop => stop());
      window.removeEventListener('focus', load);
    };
  });

  /** Kaydı süren değişiklik: ayar olayı dönene kadar eski yere sıçramasın. */
  let draft = $state.raw<{ places: WidgetPlace[]; list: string[] } | null>(null);
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  const list = $derived((draft?.list ?? f.widgetList).filter(isWidget));
  const saved = $derived(draft?.places ?? f.widgetPlaces);
  /** Masaüstündeki pencereyle aynı: hava yalnız açılıp şehir seçilince (widgets/streams.svelte.ts). */
  const usable = (id: WidgetId) => id !== 'weather' || (f.widgetWeather && f.weatherCity !== '');
  const shown = (ids: readonly WidgetId[], places: readonly WidgetPlace[]) => resolve(ids.filter(usable), places, screens);
  const places = $derived(shown(list, saved));
  const spare = $derived(WIDGET_IDS.filter(id => usable(id) && !list.includes(id)));
  /** İkinci AI aracı hesabı var mı; yoksa göstergesi önerilmez (eklenmişse listede kalır). */
  const two = $derived(second({ prefs: railPrefs(data.settings), accounts: data.limits, agents: [], now: 0 }));
  const offer = $derived(groups(spare, data.settings.modules, two));
  const listed = $derived(groups(WIDGET_IDS, data.settings.modules, two || (desktop ? list : f.drawerList).includes('gauge-claude2')));
  const unfit = $derived(screens.length ? list.filter(id => usable(id) && !places.some(p => p.id === id)) : []);
  const chosen = $derived(places.find(p => p.id === picked) ?? places[0] ?? null);

  /** Klavyeyle art arda basışlar tek kayıtta birleşir (`soon`); fareyle bırakınca hemen yazılır. */
  function commit(next: readonly Place[], ids: readonly WidgetId[], soon = false): void {
    draft = { places: merge(saved, next, screens), list: [...ids] };
    clearTimeout(saveTimer);
    if (soon) saveTimer = setTimeout(flush, 140);
    else void flush();
  }
  async function flush(): Promise<void> {
    clearTimeout(saveTimer);
    const mine = draft;
    if (!mine) return;
    await update(s => {
      s.features.widgetPlaces = mine.places;
      s.features.widgetList = mine.list;
    });
    if (draft === mine) draft = null;
  }
  function put(next: Place, soon = false): void {
    message = '';
    commit(places.map(p => (p.id === next.id ? next : p)), list, soon);
  }
  function add(id: WidgetId): void {
    const ids = [...list, id];
    const next = shown(ids, saved);
    commit(next, ids);
    picked = id;
    message = screens.length && usable(id) && !next.some(p => p.id === id) ? `${WIDGET_NAMES[id]} bu ekrana sığmadı. Önce bir widget'ı küçült ya da kaldır.` : '';
  }
  /** Kaldırılanın yeri unutulmaz: geri eklenince oraya döner. */
  function remove(id: WidgetId): void {
    commit(places, list.filter(w => w !== id));
    if (picked === id) picked = null;
    message = `${WIDGET_NAMES[id]} masaüstünden kaldırıldı.`;
  }
  async function removeAndFocus(id: WidgetId): Promise<void> {
    remove(id);
    // Klavyeyle kaldıran aynı yerden geri ekleyebilsin.
    await tick();
    panel?.querySelector<HTMLElement>(`[data-add="${id}"]`)?.focus();
  }
  const sized = (p: Place, size: SizeName) => {
    const s = screens.find(s => s.id === p.screen);
    return p.pinned || !s ? null : withSize(p, size, s, places);
  };
  function pin(p: Place): void {
    const { pinned, ...rest } = p;
    put(pinned ? rest : { ...rest, pinned: true });
  }
  function sendTo(p: Place, s: MapScreen): void {
    const next = toScreen(p, s, places, screens);
    if (next) put(next);
    else message = 'O ekranda boş yer yok.';
  }

  /** Modelde ya da kaydırıcıda oynatılan çentik: gerçek çentik hemen izler, ayar bırakınca yazılır. */
  let bend = $state.raw<NotchAt | null>(null);
  let bendTimer: ReturnType<typeof setTimeout> | undefined;
  let frame = 0;
  const notchAt = $derived<NotchAt>(bend ?? { side: f.notchSide, y: f.notchY });
  /** Gerçek boyu (Rust notch.rs `Config::size`): ray 60, ince 124; Kısayollar'da açık modüllerin simgesi kadar. */
  const cells = $derived(f.notchStyle === 'shortcuts' ? (data.settings.modules.today ? 2 : 0) + (data.settings.modules.music ? 1 : 0) + (f.water ? 1 : 0) : 0);
  const notchHeight = $derived(rail ? NUB_HEIGHT : cells ? 34 + 41.5 * cells : 124);

  function turn(at: NotchAt | null, how: 'live' | 'done' | 'soon'): void {
    clearTimeout(bendTimer);
    bend = at;
    if (!at) return show(null);
    if (how !== 'done') {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => show(at));
    }
    if (how === 'soon') bendTimer = setTimeout(settle, 300);
    else if (how === 'done') void settle();
  }
  function show(at: NotchAt | null): void {
    cancelAnimationFrame(frame);
    if (notchOn) void call('widgets_notch_live', at ? { ...at } : {});
  }
  async function settle(): Promise<void> {
    clearTimeout(bendTimer);
    cancelAnimationFrame(frame);
    const mine = bend;
    if (!mine) return;
    await update(s => {
      s.features.notchSide = mine.side;
      s.features.notchY = mine.y;
    });
    if (bend !== mine) return;
    bend = null;
    show(null);
  }
  onDestroy(() => {
    void flush();
    void settle();
  });

  const SCOPES: [Features['drawerScope'], string][] = [['desktop', 'Yalnız masaüstünde'], ['everywhere', 'Bütün uygulamalarda']];
  const hint = $derived(
    message ||
      (!desktop
        ? notchOn
          ? 'Renkli çentiği yukarı, aşağı ya da öbür kenara sürükle. Klavyede: çentiğe gel, ok tuşları.'
          : 'Kenar çentiği kapalı. Aşağıdaki Çekmece bölümünden açabilirsin.'
        : unfit.length
          ? `Bu ekrana sığmadı: ${unfit.map(id => WIDGET_NAMES[id]).join(', ')}`
          : "Widget'ı sürükle; kesikli çerçeve oturacağı yeri gösterir. Klavyede: ok tuşları taşır (Shift ile hızlı), Delete kaldırır."),
  );
  /** Widget'ın verisi kapalıysa nedeni. */
  const missing = $derived<Partial<Record<WidgetId, string>>>({
    ...(f.widgetWeather && f.weatherCity ? {} : { weather: 'Hava durumu kapalı ya da şehir seçilmedi; görünmez.' }),
    ...(data.settings.modules.music ? {} : { music: 'Müzik modülü kapalı.' }),
    ...(data.settings.modules.system ? {} : { system: 'Sistem modülü kapalı.' }),
    ...(data.settings.modules.agents ? {} : { ai: 'AI modülü kapalı.' }),
    ...(f.planLimit ? {} : { limit: 'Claude limit kartları kapalı; Özellikler sayfasından açılır.' }),
    ...(data.settings.modules.agenda ? {} : { calendar: 'Ajanda modülü kapalı; planlar görünmez.' }),
    ...(f.water ? {} : { water: 'Su ve mola kapalı.' }),
    ...Object.fromEntries(GAUGE_WIDGETS.flatMap(id => {
      const ring = ringOf(id);
      const why = ring && shutGauge(ring, data.settings.modules);
      return why ? [[id, `${why.title}.`]] : [];
    })),
    ...(data.settings.modules.today ? {} : { todos: 'Bugün modülü kapalı.', timer: 'Bugün modülü kapalı.' }),
  });
</script>

{#snippet offered(id: WidgetId, name: string, why?: string)}
  <div class="row" class:disabled={!!why}>
    <span class="tx">{name}{#if why}<small>{why}</small>{/if}</span>
    <button class="btn" data-add={id} disabled={!!why} aria-label="{WIDGET_NAMES[id]}: masaüstüne ekle" onclick={() => add(id)}>Ekle</button>
  </div>
{/snippet}
{#snippet line(id: WidgetId, name: string, off = false)}
  <div class="line">
    <span>{name}{#if missing[id]}<small>{missing[id]}{#if id === 'weather'}&nbsp;<button class="link" onclick={() => go('ozellikler', 'Hava durumu')}>Hava durumu</button>{/if}</small>{/if}</span>
    {#if desktop}
      <input class="switch" type="checkbox" role="switch" aria-label="{WIDGET_NAMES[id]}: masaüstü" checked={list.includes(id)} disabled={off && !list.includes(id)} onchange={e => (e.currentTarget.checked ? add(id) : remove(id))} />
    {:else}
      <input class="switch" type="checkbox" role="switch" aria-label="{WIDGET_NAMES[id]}: çekmece" checked={f.drawerList.includes(id)} disabled={off && !f.drawerList.includes(id)} onchange={e => toggleDrawer(id, e.currentTarget.checked)} />
    {/if}
  </div>
{/snippet}

<header class="page-head">
  <h1>Widget'lar</h1>
  <p>Saat, hava, müzik ve diğer kartlar ya masaüstünde sabit durur ya da ekran kenarındaki çentikten açılır.</p>
</header>

<section class="group">
  <label class="row">
    <span class="ic"><Icon name="grid" /></span>
    <span class="tx">
      <b>Widget'ları kullan</b>
      <small>Kapalıyken pencere kurulmaz, bellek tutulmaz, hiçbir veri okunmaz.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.widgets} onchange={e => set('widgets', e.currentTarget.checked)} />
  </label>
  <div class="row" class:disabled={!f.widgets}>
    <span class="ic"><Icon name="pc" /></span>
    <span class="tx">
      <b>Widget'ların yeri</b>
      <small>{desktop ? 'Masaüstünde, uygulama pencerelerinin arkasında durur. Kenarda çentik olmaz.' : 'Masaüstünde durmaz; ekranın kenarındaki çentiğe gidince açılır.'}</small>
    </span>
    <span class="seg" role="radiogroup" aria-label="Widget'ların yeri">
      {#each PLACES as [on, name] (name)}<button type="button" role="radio" disabled={!f.widgets} aria-checked={desktop === on} class:on={desktop === on} onclick={() => settleAt(on)}>{name}</button>{/each}
    </span>
  </div>
  <div class="row" class:disabled={!f.widgets}>
    <span class="ic"><Icon name="island" /></span>
    <span class="tx">
      <b>Çentikte ne açılsın</b>
      <small>{opening.text}{#if opening.link}&nbsp;<button class="link" onclick={opening.open}>{opening.link}</button>{/if}</small>
      {#if f.widgets}{#each shut as s (s.id)}<small><strong>{s.name}:</strong> {s.why}&nbsp;<button class="link" onclick={() => go('moduller', s.row)}>Modüller</button></small>{/each}{/if}
    </span>
    <span class="seg" role="radiogroup" aria-label="Çentikte ne açılsın">
      {#each OPENS as { id, name } (id)}<button type="button" role="radio" disabled={!can(id)} aria-checked={kind === id} class:on={kind === id} onclick={() => set('drawerKind', id)}>{name}</button>{/each}
    </span>
  </div>
  {#if __LOGO__}
    <div class="row" class:disabled={!can('ai')}>
      <span class="ic"><Icon name="ai" /></span>
      <span class="tx">
        <b>AI görünümü</b>
        <small>Çentikte AI açılınca halkaların ortasında Zody ya da Claude ve Codex logosu durur.</small>
      </span>
      <span class="seg" role="radiogroup" aria-label="AI görünümü">
        {#each AI_FACES as [id, name] (id)}<button type="button" role="radio" disabled={!can('ai')} aria-checked={f.railFace === id} class:on={f.railFace === id} onclick={() => set('railFace', id)}>{name}</button>{/each}
      </span>
    </div>
  {/if}
  <div class="row" class:disabled={!can('system')}>
    <span class="ic"><Icon name="chart" /></span>
    <span class="tx">
      <b>Bilgisayar görünümü</b>
      <small>Çentikte Bilgisayar açılınca halkaların ortasında simge ya da derece durur.</small>
    </span>
    <span class="seg" role="radiogroup" aria-label="Bilgisayar görünümü">
      {#each SYSTEM_FACES as [id, name] (id)}<button type="button" role="radio" disabled={!can('system')} aria-checked={f.railSystemFace === id} class:on={f.railSystemFace === id} onclick={() => set('railSystemFace', id)}>{name}</button>{/each}
    </span>
  </div>
  <div class="row">
    <span class="ic"><Icon name="ring" /></span>
    <span class="tx">
      <b>Göstergelerin ortası</b>
      <small>Gösterge widget'larında işlemci, ekran kartı ve bellek halkalarının ortasında simge ya da derece durur. Hangi halkaların görüneceğini Düzenle açıkken karttan seç.</small>
    </span>
    <span class="seg" role="radiogroup" aria-label="Göstergelerin ortası">
      {#each GAUGE_FACES as [id, name] (id)}<button type="button" role="radio" disabled={!f.widgets} aria-checked={f.gaugesFace === id} class:on={f.gaugesFace === id} onclick={() => set('gaugesFace', id)}>{name}</button>{/each}
    </span>
  </div>
  <div class="row">
    <span class="ic"><Icon name="palette" /></span>
    <div class="tx">
      <b>Widget görünümü</b>
      <small>Renkler temandan gelir.</small>
      <div class="looks" role="radiogroup" aria-label="Widget görünümü">
        {#each LOOKS as look (look.id)}
          <button type="button" role="radio" aria-checked={f.widgetLook === look.id} class="look {look.id}" class:on={f.widgetLook === look.id} onclick={() => set('widgetLook', look.id)}>
            <span class="demo" aria-hidden="true"><i></i><i></i><i></i></span>
            <span><strong>{look.name}</strong><small>{look.note}</small></span>
          </button>
        {/each}
      </div>
    </div>
  </div>
</section>

{#if f.widgets}
  <section class="group">
    <h3>Yerleşim</h3>
    <div class="plan">
      <div class="two">
        <div class="model">
          {#if screens.length}
            <ScreenMap
              {screens}
              places={desktop ? places : []}
              mode={desktop ? 'desktop' : 'notch'}
              selected={chosen?.id ?? null}
              notch={notchOn ? { ...notchAt, height: notchHeight } : null}
              {glide}
              select={id => ((picked = id), (message = ''))}
              place={put}
              remove={removeAndFocus}
              {turn}
              say={text => (message = text)}
            />
          {/if}
          <p class="hint" role="status">{hint}</p>
        </div>
        {#if desktop}
          <div class="side" bind:this={panel}>
            <div class="box">
              {#if chosen}
                {@const current = sizeName(chosen)}
                <div class="row">
                  <span class="tx"><b>{WIDGET_NAMES[chosen.id]}</b><small>Seçili widget</small></span>
                  <button class="btn" onclick={() => removeAndFocus(chosen.id)}>Kaldır</button>
                </div>
                <div class="row">
                  <span class="tx"><b>Boyut</b></span>
                  <span class="seg" role="radiogroup" aria-label="{WIDGET_NAMES[chosen.id]}: boyut">
                    {#each Object.entries(SIZES) as [key, s] (key)}
                      {@const next = sized(chosen, key as SizeName)}
                      <button type="button" role="radio" aria-checked={current === key} class:on={current === key} disabled={!next} title={next || chosen.pinned ? undefined : 'Bu boy için boş yer yok'} onclick={() => next && put(next)}>{s.title}</button>
                    {/each}
                  </span>
                </div>
                {#if screens.length > 1}
                  <div class="row">
                    <span class="tx"><b>Ekran</b></span>
                    <span class="seg" role="radiogroup" aria-label="{WIDGET_NAMES[chosen.id]}: ekran">
                      {#each screens as s, i (s.id)}<button type="button" role="radio" aria-label={screenName(s, i)} aria-checked={chosen.screen === s.id} class:on={chosen.screen === s.id} disabled={chosen.pinned} onclick={() => chosen.screen !== s.id && sendTo(chosen, s)}>{screenName(s, i).slice(6)}</button>{/each}
                    </span>
                  </div>
                {/if}
                <label class="row">
                  <span class="tx"><b>Yerine sabitle</b></span>
                  <input class="switch" type="checkbox" role="switch" checked={!!chosen.pinned} onchange={() => pin(chosen)} />
                </label>
              {:else}
                <div class="row"><span class="tx"><strong>Masaüstünde widget yok</strong><small>Listeden birini ekle.</small></span></div>
              {/if}
            </div>
            <div class="box">
              {#each offer.plain as id (id)}{@render offered(id, WIDGET_NAMES[id])}{/each}
              {#if offer.gauges.length}
                <div class="row"><span class="tx"><strong>Göstergeler</strong></span></div>
                {#each offer.gauges as g (g.id)}{@render offered(g.id, g.name, g.why)}{/each}
              {/if}
              {#if !offer.plain.length && !offer.gauges.length}
                <div class="row"><span class="tx"><strong>Eklenecek widget yok</strong><small>Kaldırdıkların burada görünür.</small></span></div>
              {/if}
            </div>
          </div>
        {:else}
          <div class="side one">
            <div class="box">
              <div class="row" class:disabled={!notchOn || rail}>
                <span class="tx">
                  <b>Çentik biçimi</b>
                  <small>{rail ? "AI ve Bilgisayar'da çentik kısa ve noktalıdır; biçim yalnız Widget'lar seçiliyken uygulanır." : 'İnce: siyah bir çıkıntı, bütün çekmeceyi açar. Kısayollar: yapılacaklar, müzik, sayaç ve su; üzerine geldiğin tek widget açılır.'}</small>
                </span>
                <span class="seg" role="radiogroup" aria-label="Çentik biçimi">
                  {#each STYLES as [id, name] (id)}<button type="button" role="radio" disabled={!notchOn || rail} aria-checked={f.notchStyle === id} class:on={f.notchStyle === id} onclick={() => set('notchStyle', id)}>{name}</button>{/each}
                </span>
              </div>
              <div class="row">
                <span class="tx">
                  <b>Kenar</b>
                  <small>Çentik ve çekmece ekranın hangi yanında dursun.</small>
                </span>
                <span class="seg" role="radiogroup" aria-label="Kenar">
                  {#each SIDES as [id, name] (id)}<button type="button" role="radio" aria-checked={notchAt.side === id} class:on={notchAt.side === id} onclick={() => turn({ side: id, y: notchAt.y }, 'done')}>{name}</button>{/each}
                </span>
              </div>
              <div class="row">
                <span class="tx">
                  <b>Çentiğin yüksekliği</b>
                  <small>Gerçek çentiği tutup sürükleyerek de değişir; bütün ekranlarda aynıdır.</small>
                </span>
                <input class="range" type="range" min="0" max="100" aria-label="Çentiğin yüksekliği, yukarıdan aşağıya" value={notchAt.y} oninput={e => turn({ side: notchAt.side, y: Number(e.currentTarget.value) }, 'live')} onchange={e => turn({ side: notchAt.side, y: Number(e.currentTarget.value) }, 'done')} />
                <output>%{Math.round(notchAt.y)}</output>
              </div>
            </div>
          </div>
        {/if}
      </div>
    </div>
  </section>

  {#if desktop}
    <section class="group">
      <h3>Masaüstü</h3>
      <div class="row">
        <span class="ic"><Icon name="spark" /></span>
        <span class="tx">
          <b>Masaüstünü düzenle</b>
          <small>Widget'ları sürükle, kenarından boyutlandır, ekle ya da kaldır. Bir widget'a sağ tıklayınca da açılır; Esc ile biter. Dock açıksa karoları da aynı anda düzenlenir.</small>
        </span>
        <button class="btn" onclick={() => edit('desktop')}>Düzenle</button>
      </div>
    </section>
  {:else}
    <section class="group">
      <h3>Çekmece</h3>
      <label class="row">
        <span class="ic"><Icon name="island" /></span>
        <span class="tx">
          <b>Kenar çentiği</b>
          <small>Her ekranın kenarında durur, üzerine gidince çekmece açılır, fareyi çekince kapanır. Tam ekranda gizlenir. Kapalıyken çekmeceyi yalnız {data.settings.shortcuts.widgets || 'kısayol'} açar.</small>
        </span>
        <input class="switch" type="checkbox" role="switch" checked={f.widgetsEdge} onchange={e => set('widgetsEdge', e.currentTarget.checked)} />
      </label>
      <div class="row" class:disabled={!notchOn}>
        <span class="ic"><Icon name="pc" /></span>
        <span class="tx">
          <b>Çentik nerede görünsün</b>
          <small>{f.drawerScope === 'desktop' ? 'Ekranda açık pencere varken gizlenir, küçültünce geri gelir. Kısayol hep açar.' : 'Pencerelerin üstünde de durur, yalnız tam ekranda gizlenir.'}</small>
        </span>
        <span class="seg" role="radiogroup" aria-label="Çentik nerede görünsün">
          {#each SCOPES as [id, name] (id)}<button type="button" role="radio" disabled={!notchOn} aria-checked={f.drawerScope === id} class:on={f.drawerScope === id} onclick={() => set('drawerScope', id)}>{name}</button>{/each}
        </span>
      </div>
      <div class="row">
        <span class="ic"><Icon name="spark" /></span>
        <span class="tx">
          <b>Çekmeceyi düzenle</b>
          <small>Widget'ları sırala, boyutlandır, ekle ya da kaldır. Çekmecenin düzeni masaüstününkinden ayrı saklanır.</small>
        </span>
        <button class="btn" onclick={() => edit('drawer')}>Düzenle</button>
      </div>
    </section>
  {/if}

  <section class="group">
    <h3>{desktop ? 'Masaüstündeki' : 'Çekmecedeki'} widget'lar</h3>
    <div class="list">
      {#each listed.plain as id (id)}{@render line(id, WIDGET_NAMES[id])}{/each}
    </div>
    <h3>Göstergeler</h3>
    <div class="list">
      {#each listed.gauges as g (g.id)}{@render line(g.id, g.name, !!g.why)}{/each}
    </div>
    <div class="row">
      <span class="ic"><Icon name="motion" /></span>
      <span class="tx">
        <b>Yerleşimi sıfırla</b>
        <small>Yer ve boylar unutulur, widget'lar yeniden dizilir. {desktop ? 'Sabitlediklerin yerinde kalır, seçtiğin' : 'Seçtiğin'} widget'lar değişmez.</small>
      </span>
      {#if desktop}
        <button class="btn" disabled={!f.widgetPlaces.some(p => !p.pinned)} onclick={() => set('widgetPlaces', f.widgetPlaces.filter(p => p.pinned))}>Sıfırla</button>
      {:else}
        <button class="btn" disabled={!f.drawerPlaces.length} onclick={() => set('drawerPlaces', [])}>Sıfırla</button>
      {/if}
    </div>
  </section>
{/if}

<style>
  .looks {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
    gap: 10px;
    margin-top: 10px;
  }
  .look {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: 14px;
    background: var(--surface);
    color: var(--text);
    text-align: left;
    cursor: pointer;
  }
  .look.on {
    border-color: var(--accent);
  }
  .look strong {
    display: block;
    font-size: 13px;
    font-weight: 650;
  }
  .demo {
    flex: none;
    display: grid;
    grid-template-columns: 24px 24px;
    gap: 4px;
  }
  .demo i {
    height: 20px;
    border-radius: 7px;
    background: var(--island);
    box-shadow: inset 0 0 0 1px var(--line-strong);
  }
  .demo i:last-child {
    grid-column: span 2;
  }
  .look.island .demo i {
    background: var(--dock-tile);
  }
  .look.island .demo i:last-child {
    background: linear-gradient(90deg, var(--accent) 45%, var(--dock-tile) 45%);
  }
  .look.black .demo i {
    background: #0b0b0d;
  }
  .look.black .demo i:last-child {
    background: linear-gradient(90deg, var(--accent) 45%, #0b0b0d 45%);
  }
  .look.color .demo i:nth-child(1) {
    background: #1d7a5b;
  }
  .look.color .demo i:nth-child(2) {
    background: #ffd75e;
  }
  .look.color .demo i:nth-child(3) {
    background: #a9d8ff;
  }
  .range {
    width: 170px;
    flex: none;
    accent-color: var(--accent);
  }
  output {
    min-width: 4ch;
    text-align: right;
    color: var(--text-2);
    font-size: var(--fs-12);
    font-variant-numeric: tabular-nums;
  }
  .plan {
    container-type: inline-size;
    display: grid;
    gap: 14px;
    padding: 10px 18px 18px;
  }
  .two {
    display: grid;
    gap: 14px;
  }
  .model {
    min-width: 0;
  }
  .hint {
    margin: 10px 0 0;
    min-height: 2.6em;
    color: var(--text-3);
    font-size: var(--fs-12);
    line-height: 1.3;
  }
  .side {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(250px, 1fr));
    align-items: start;
    gap: 12px;
  }
  .side.one {
    grid-template-columns: minmax(0, 1fr);
  }
  /* Geniş pencerede ayarlar modelin yanına geçer. */
  @container (min-width: 820px) {
    .two {
      grid-template-columns: minmax(0, 1fr) 300px;
      align-items: start;
    }
    .side {
      grid-template-columns: minmax(0, 1fr);
    }
    .side.one .row {
      flex-wrap: wrap;
      gap: 8px 14px;
    }
    .side.one .tx {
      flex-basis: 100%;
    }
  }
  .box {
    border-radius: 12px;
    background: var(--surface);
    overflow: hidden;
  }
  .box .row {
    min-height: 46px;
    padding: 8px 12px;
    gap: 10px;
  }
  .box .seg button {
    padding: 0 9px;
  }
  /* Bütünü soluk satırda düğme bir daha soldurulmaz. */
  .box .seg button:disabled:not(.on),
  .row:not(.disabled) > .seg button:disabled:not(.on) {
    opacity: 0.45;
    pointer-events: none;
  }
  /* Dar kutuda açıklama kesilmesin. */
  .box .tx small {
    -webkit-line-clamp: none;
    line-clamp: none;
  }
  .box strong {
    font-weight: 600;
  }
  .line {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    min-height: 42px;
    padding: 4px 16px;
    border-bottom: 1px solid var(--line);
  }
  .line small {
    display: block;
    color: var(--text-3);
    font-size: 11.5px;
  }
  .disabled {
    opacity: 0.55;
  }
</style>
