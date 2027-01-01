<script lang="ts">
  // Widget'lar: aç/kapat, yer, görünüm ve masaüstü yerleşimi. Çentikteki çekmecenin ayarları Centik.svelte'te.
  // Masaüstünün yerleri iki yerden değişir: masaüstünde düzenleme kipi (Rust `widgets_edit`) ve buradaki ekran modeli
  // (ScreenMap). İkisi de aynı ayarı yazar, `settings://changed` ötekine hemen ulaştırır; yerleşim kuralları ortaktır
  // (widgets/layout.ts). Düzenleme kapalıyken model çizilmez, ekranlar sorulmaz.
  import { onDestroy, tick } from 'svelte';
  import ScreenMap, { screenName, type MapScreen } from '../ScreenMap.svelte';
  import { call } from '../../lib/ipc';
  import { motionLevel, osReducedMotion } from '../../lib/motion';
  import { widgetOn } from '../../lib/parts';
  import { data } from '../../lib/store.svelte';
  import type { WidgetLook, WidgetPlace } from '../../lib/types';
  import { GAUGE_FACES } from '../../widgets/gauges';
  import { isWidget, merge, resolve, SIZES, sizeName, toScreen, withSize, type Place, type SizeName } from '../../widgets/layout';
  import { WIDGET_NAMES, type WidgetId } from '../../widgets/model';
  import { go, update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import Looks from '../ui/Looks.svelte';
  import More from '../ui/More.svelte';
  import Row from '../ui/Row.svelte';
  import Seg from '../ui/Seg.svelte';
  import WidgetList from '../WidgetList.svelte';
  import { set, settleAt, watchScreens } from '../widgets.svelte';

  const f = $derived(data.settings.features);
  const desktop = $derived(f.widgetsDesktop);

  const LOOKS: { id: WidgetLook; name: string }[] = [{ id: 'island', name: 'Sade' }, { id: 'black', name: 'Siyah' }, { id: 'color', name: 'Renkli' }];
  /** Resimdeki üç kart ve çizgi. */
  const PIC: Record<WidgetLook, [string, string, string, string]> = {
    island: ['var(--pic)', 'var(--pic)', 'var(--pic)', 'var(--accent)'],
    black: ['#000', '#000', '#000', 'var(--pic-2)'],
    color: ['#1f7a5c', '#ffd35c', '#a7d8ff', 'none'],
  };
  const PLACES = [{ id: true, name: 'Masaüstünde' }, { id: false, name: 'Yan çentikte' }];
  const FACES = GAUGE_FACES.map(([id, name]) => ({ id, name }));

  function move(onDesktop: boolean): void {
    if (onDesktop === desktop) return;
    message = '';
    void settleAt(onDesktop);
  }

  // ── Ekran modeli ──
  let editing = $state(false);
  let picked = $state<WidgetId | null>(null);
  let message = $state('');
  let panel = $state<HTMLElement>();
  const map = watchScreens(() => editing && f.widgets && desktop);
  const screens = $derived(map.list);
  const glide = $derived(motionLevel(data.settings.island, osReducedMotion()) === 'full');

  /** Kaydı süren değişiklik: ayar olayı dönene kadar eski yere sıçramasın. */
  let draft = $state.raw<{ places: WidgetPlace[]; list: string[] } | null>(null);
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  const list = $derived((draft?.list ?? f.widgetList).filter(isWidget));
  const saved = $derived(draft?.places ?? f.widgetPlaces);
  /** Masaüstündeki pencereyle aynı: hava yalnız açılıp şehir seçilince (widgets/streams.svelte.ts). */
  const usable = (id: WidgetId) => id !== 'weather' || (widgetOn(data.settings, 'weather') && f.weatherCity !== '');
  const shown = (ids: readonly WidgetId[], places: readonly WidgetPlace[]) => resolve(ids.filter(usable), places, screens);
  const places = $derived(shown(list, saved));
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
  onDestroy(() => void flush());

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

  const hint = $derived(
    message ||
      (unfit.length
        ? `Bu ekrana sığmadı: ${unfit.map(id => WIDGET_NAMES[id]).join(', ')}`
        : "Widget'ı sürükle; kesikli çerçeve oturacağı yeri gösterir. Klavyede: ok tuşları taşır (Shift ile hızlı), Delete kaldırır."),
  );
</script>

<Group>
  <Row id="widget.widgetlari-goster" checked={f.widgets} onchange={on => set('widgets', on)} />
  {#if f.widgets}
    <Row
      id="widget.nerede-dursun"
      text={desktop ? 'Masaüstünde, uygulama pencerelerinin arkasında durur. Kenarda çentik olmaz.' : 'Masaüstünde durmaz; ekranın kenarındaki çentiğe gidince açılır.'}
    >
      <Seg label="Nerede dursun" options={PLACES} value={desktop} onpick={move} />
    </Row>
    <Row id="widget.gorunum" wide>
      <Looks label="Görünüm" options={LOOKS} value={f.widgetLook} onpick={id => set('widgetLook', id)} cols={3}>
        {#snippet pic(id)}
          {@const [a, b, c, mark] = PIC[id]}
          <g stroke="#ffffff24">
            <rect x="22" y="10" width="34" height="22" rx="6" fill={a} />
            <rect x="62" y="10" width="34" height="22" rx="6" fill={b} />
            <rect x="22" y="38" width="74" height="22" rx="6" fill={c} />
          </g>
          <rect x="28" y="45" width="8" height="8" rx="3" fill={mark} />
        {/snippet}
      </Looks>
    </Row>
  {/if}
  {#if f.widgets && !desktop}
    <Row id="widget.widgetlari-duzenle" text="Widget'lar yan çentikte; düzeni o sayfada.">
      <button type="button" class="btn" onclick={() => go('centik', 'centik.cekmecedeki-widgetlar')}>Yan çentik</button>
    </Row>
  {:else if f.widgets}
    <Row id="widget.widgetlari-duzenle">
      <button type="button" class="btn" aria-expanded={editing} onclick={() => (editing = !editing)}>{editing ? 'Kapat' : 'Düzenle'}</button>
    </Row>
    {#if editing}
      <div class="sub" bind:this={panel}>
        <div class="item">
          <span class="tx"><b>Masaüstünü düzenle</b><small>Widget'ları sürükle, kenarından boyutlandır, ekle ya da kaldır. Bir widget'a sağ tıklayınca da açılır; Esc ile biter. Dock açıksa karoları da aynı anda düzenlenir.</small></span>
          <button type="button" class="btn primary" onclick={() => call('widgets_edit', { target: 'desktop', on: true })}>Masaüstünde düzenle</button>
        </div>
        {#if screens.length}
          <ScreenMap
            {screens}
            {places}
            mode="desktop"
            selected={chosen?.id ?? null}
            notch={null}
            {glide}
            select={id => ((picked = id), (message = ''))}
            place={put}
            remove={removeAndFocus}
            turn={() => {}}
            say={text => (message = text)}
          />
        {/if}
        <p class="hint" role="status">{hint}</p>
        <div class="box">
          {#if chosen}
            {@const current = sizeName(chosen)}
            <div class="item">
              <span class="tx"><b>{WIDGET_NAMES[chosen.id]}</b><small>Seçili widget</small></span>
              <button type="button" class="btn" onclick={() => removeAndFocus(chosen.id)}>Kaldır</button>
            </div>
            <div class="item">
              <span class="tx"><b>Boyut</b></span>
              <span class="seg" role="radiogroup" aria-label="{WIDGET_NAMES[chosen.id]}: boyut">
                {#each Object.entries(SIZES) as [key, s] (key)}
                  {@const next = sized(chosen, key as SizeName)}
                  <button type="button" role="radio" aria-checked={current === key} class:on={current === key} disabled={!next} title={next || chosen.pinned ? undefined : 'Bu boy için boş yer yok'} onclick={() => next && put(next)}>{s.title}</button>
                {/each}
              </span>
            </div>
            {#if screens.length > 1}
              <div class="item">
                <span class="tx"><b>Ekran</b></span>
                <span class="seg" role="radiogroup" aria-label="{WIDGET_NAMES[chosen.id]}: ekran">
                  {#each screens as s, i (s.id)}<button type="button" role="radio" aria-label={screenName(s, i)} aria-checked={chosen.screen === s.id} class:on={chosen.screen === s.id} disabled={chosen.pinned} onclick={() => chosen.screen !== s.id && sendTo(chosen, s)}>{screenName(s, i).slice(6)}</button>{/each}
                </span>
              </div>
            {/if}
            <label class="item">
              <span class="tx"><b>Yerine sabitle</b></span>
              <input class="switch" type="checkbox" role="switch" checked={!!chosen.pinned} onchange={() => pin(chosen)} />
            </label>
          {:else}
            <div class="item"><span class="tx"><b>Masaüstünde widget yok</b><small>Listeden birini ekle.</small></span></div>
          {/if}
        </div>
        <WidgetList where="masaüstü" {list} toggle={(id, on) => (on ? add(id) : remove(id))} />
      </div>
    {/if}
  {/if}
</Group>

<More page="widget">
  {#if f.widgets}
    <Row id="widget.halkalarin-ortasi">
      <Seg label="Halkaların ortası" options={FACES} value={f.gaugesFace} onpick={id => set('gaugesFace', id)} />
    </Row>
    {#if desktop}
      <Row id="widget.yerlesimi-sifirla">
        <button type="button" class="btn" disabled={!f.widgetPlaces.some(p => !p.pinned)} onclick={() => set('widgetPlaces', f.widgetPlaces.filter(p => p.pinned))}>Sıfırla</button>
      </Row>
    {/if}
  {/if}
</More>

<style>
  .sub {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
  }
  .item {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 14px;
    min-height: 40px;
  }
  .tx {
    flex: 1 1 180px;
    min-width: 0;
  }
  .tx b {
    font-weight: 600;
  }
  .tx small {
    display: block;
    color: var(--text-3);
    font-size: var(--fs-12);
  }
  .hint {
    margin: 0;
    min-height: 2.6em;
    color: var(--text-3);
    font-size: var(--fs-12);
    line-height: 1.3;
  }
  .box {
    display: grid;
    gap: 4px;
    padding: 8px 12px;
    border-radius: 12px;
    background: var(--surface-2);
  }
</style>
