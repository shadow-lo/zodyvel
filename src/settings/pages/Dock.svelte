<script lang="ts">
  // Dock (D1): Windows görev çubuğunun yerine ekranın altında Zodyvel çubuğu. Varsayılan kapalı. Ayar kendi
  // dosyasında (dock.json) durur; Windows çubuğu her durumda tepsi menüsünden geri getirilebilir.
  import { onMount } from 'svelte';
  import { data } from '../../lib/store.svelte';
  import { go, update } from '../state.svelte';
  import { panelLookOf, type PanelLook } from '../../dock/panel-kind';
  import { dockLook, type DockTheme } from '../../dock/pixel-dock';
  import { PIXEL_TONES, pixelToneById } from '../../lib/pixel';
  import { missingTiles } from '../../dock/tile-view';
  import { TILE_IDS, TILES, type Looks as TileLooks, type TileId } from '../../dock/tiles';
  import { call, callOrThrow, on } from '../../lib/ipc';
  import Group from '../ui/Group.svelte';
  import Looks from '../ui/Looks.svelte';
  import More from '../ui/More.svelte';
  import Row from '../ui/Row.svelte';
  import Seg from '../ui/Seg.svelte';

  type AutoHide = 'off' | 'maximized' | 'always';
  type Screens = 'primary' | 'all';
  type Style = 'pill' | 'islands' | 'corners' | 'bar';
  type DockPrefs = {
    enabled: boolean;
    keepWindowsBar: boolean;
    autoHide: AutoHide;
    screens: Screens;
    style: Style;
    size: 'large' | 'compact';
    widgets: TileId[];
    looks: TileLooks;
    zodyHere: boolean;
    searchButton: boolean;
    theme: DockTheme;
    panel: PanelLook;
    endTask: boolean;
  };
  type DockState = { prefs: DockPrefs; taskbarHidden: boolean; error: string | null };

  const STYLES: { id: Style; name: string }[] = [{ id: 'pill', name: 'Kapsül' }, { id: 'islands', name: 'Üç ada' }, { id: 'corners', name: 'Köşeler' }, { id: 'bar', name: 'Çubuk' }];
  const SIZES: { id: DockPrefs['size']; name: string }[] = [{ id: 'large', name: 'Büyük' }, { id: 'compact', name: 'Küçük' }];
  const SCREENS: { id: Screens; name: string }[] = [{ id: 'primary', name: 'Yalnız ana ekran' }, { id: 'all', name: 'Tüm ekranlar' }];
  const PANELS: { id: PanelLook; name: string }[] = [{ id: 'filled', name: 'Dolgulu' }, { id: 'cards', name: 'Kartlı' }];
  type Bar = [x: number, y: number, w: number, h: number, r: number];
  /** Biçim resimleri: çubuğun parçaları, en sonda vurgu renginde Başlat. */
  const PIC: Record<Style, Bar[]> = {
    pill: [[24, 48, 72, 14, 7], [29, 51, 8, 8, 3]],
    islands: [[8, 48, 16, 14, 6], [30, 48, 50, 14, 6], [86, 48, 26, 14, 6], [12, 51, 8, 8, 3]],
    corners: [[5, 48, 26, 14, 6], [38, 48, 44, 14, 6], [89, 48, 26, 14, 6], [93, 51, 8, 8, 3]],
    bar: [[-90, 54, 300, 16, 0], [24, 58, 8, 8, 3]],
  };

  let dock = $state<DockState>({
    prefs: { enabled: false, keepWindowsBar: false, autoHide: 'off', screens: 'primary', style: 'pill', size: 'large', widgets: [], looks: {}, zodyHere: false, searchButton: true, theme: 'same', panel: 'filled', endTask: false },
    taskbarHidden: false,
    error: null,
  });
  const pixel = $derived(dockLook(dock.prefs.theme, data.settings.appearance.layout).pixel);
  let busy = $state(false);
  let imported = $state<string | null>(null);
  let editing = $state(false);
  let tips = $state(false);

  // Windows görev çubuğunun sabitleri bir kez bizim listemize (en çok 12) eklenir; Windows'a bir şey yazılmaz.
  async function importPins(): Promise<void> {
    busy = true;
    try {
      const added = await callOrThrow<number>('apps_import_windows');
      imported = added > 0 ? `${added} uygulama eklendi.` : 'Eklenecek yeni uygulama yok (zaten ekli ya da liste dolu).';
    } catch (error) {
      imported = String(error);
    }
    busy = false;
  }

  const toggleTile = (id: TileId, on: boolean) => set({ widgets: on ? [...dock.prefs.widgets, id] : dock.prefs.widgets.filter(w => w !== id) });
  /** Karonun gösterilmesi için gereken modül kapalıysa nedeni. */
  const missing = $derived(missingTiles(data.settings));

  async function set(patch: Partial<DockPrefs>): Promise<void> {
    busy = true;
    const next = await call<DockState>('dock_set', { prefs: { ...dock.prefs, ...patch } });
    if (next) dock = next;
    busy = false;
  }

  onMount(() => {
    void call<DockState>('dock_get').then(s => s && (dock = s));
    return on<DockState>('dock://state', s => (dock = s));
  });
</script>

<Group>
  <Row
    id="dock.docku-kullan"
    text={!dock.prefs.enabled ? undefined : dock.taskbarHidden ? 'Açık. Windows görev çubuğu gizli; ayarın kaydedildi, kapatınca aynen geri yazılır.' : 'Açık. Windows görev çubuğu yerinde duruyor.'}
    disabled={busy}
    checked={dock.prefs.enabled}
    onchange={enabled => set({ enabled })}
  >
    {#snippet below()}{#if dock.error}<span class="warn">{dock.error}</span>{/if}{/snippet}
    <span class="pill">Deneme</span>
  </Row>
  {#if dock.prefs.enabled}
    <Row id="dock.bicim" wide>
      <Looks label="Biçim" options={STYLES} value={dock.prefs.style ?? 'pill'} onpick={style => set({ style })} disabled={busy}>
        {#snippet pic(id)}
          {#each PIC[id] as [x, y, w, h, r], i (i)}
            <rect {x} {y} width={w} height={h} rx={r} fill={i === PIC[id].length - 1 ? 'var(--accent)' : 'var(--pic-2)'} />
          {/each}
        {/snippet}
      </Looks>
    </Row>
    <Row id="dock.boy">
      <Seg label="Boy" options={SIZES} value={dock.prefs.size ?? 'large'} onpick={size => set({ size })} disabled={busy} />
    </Row>
    <Row id="dock.docktaki-widgetlar">
      <button type="button" class="btn" aria-expanded={editing} onclick={() => (editing = !editing)}>{editing ? 'Kapat' : 'Düzenle'}</button>
    </Row>
    {#if editing}
      <div class="sub">
        <div class="line">
          <span><b>Dock'u düzenle</b><small>Karoları dock'un üstünde sürükleyerek sırala, daralt, kaldır ya da ekle. Bir karoya sağ tıklayınca da açılır; Esc ile biter.</small></span>
          <button type="button" class="btn primary" disabled={busy} onclick={() => call('widgets_edit', { target: 'dock', on: true })}>Dock'ta düzenle</button>
        </div>
        {#each TILE_IDS as id (id)}
          <label class="line">
            <span>
              {TILES[id].name}
              {#if missing[id]}
                <small>
                  {missing[id]}
                  {#if id === 'weather'}<button type="button" class="link" onclick={() => go('gunluk', 'gunluk.hava-durumu')}>Hava durumu</button>{/if}
                </small>
              {/if}
            </span>
            <input class="switch" type="checkbox" role="switch" aria-label={TILES[id].name} disabled={busy} checked={dock.prefs.widgets.includes(id)} onchange={e => toggleTile(id, e.currentTarget.checked)} />
          </label>
        {/each}
      </div>
    {/if}
    <Row id="dock.zodyyi-dockta-ac" disabled={busy} checked={dock.prefs.zodyHere ?? false} onchange={zodyHere => set({ zodyHere })} />
    <Row id="dock.ekranlar">
      <Seg label="Ekranlar" options={SCREENS} value={dock.prefs.screens} onpick={screens => set({ screens })} disabled={busy} />
    </Row>
  {/if}
</Group>

<More page="dock">
  {#if dock.prefs.enabled}
    <Row id="dock.dock-temasi" text={pixel ? "Piksel rengi adayla ortak. Kış'ta kısa süre kar yağar." : undefined}>
      <select class="pick" aria-label="Dock teması" disabled={busy} value={dock.prefs.theme ?? 'same'} onchange={e => set({ theme: e.currentTarget.value as DockTheme })}>
        <option value="same">Adayla aynı</option>
        <option value="plain">Sade</option>
        <option value="pixel">Piksel</option>
      </select>
      {#if pixel}
        <select
          class="pick"
          aria-label="Piksel rengi"
          disabled={busy}
          value={pixelToneById(data.settings.appearance.pixelTone).id}
          onchange={e => {
            const id = pixelToneById(e.currentTarget.value).id;
            void update(n => (n.appearance.pixelTone = id));
          }}
        >
          {#each PIXEL_TONES as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
        </select>
      {/if}
    </Row>
    <Row id="dock.acilan-paneller">
      <Seg label="Açılan paneller" options={PANELS} value={panelLookOf(dock.prefs.panel)} onpick={panel => set({ panel })} disabled={busy} />
    </Row>
    <Row
      id="dock.arama-tusu"
      help={`Başlat'ın yanındaki büyüteç, aramayı adada açar. "Arama çubuğu" özelliği kapalıysa ilk basışta açılır. Kapatınca tuş Dock'tan kalkar${data.settings.shortcuts.search ? `; ${data.settings.shortcuts.search} kısayolu etkilenmez` : ''}.`}
      disabled={busy}
      checked={dock.prefs.searchButton ?? true}
      onchange={searchButton => set({ searchButton })}
    />
  {/if}
  <Row id="dock.sabitleri-windowstan-al">
    {#snippet below()}{#if imported}<span class="warn">{imported}</span>{/if}{/snippet}
    <button type="button" class="btn" disabled={busy} onclick={importPins}>İçe aktar</button>
  </Row>
  {#if dock.prefs.enabled}
    <Row id="dock.windows-cubugu-da-kalsin" disabled={busy} checked={dock.prefs.keepWindowsBar} onchange={keepWindowsBar => set({ keepWindowsBar })} />
    <Row id="dock.sag-tikta-gorevi-sonlandir" disabled={busy} checked={dock.prefs.endTask ?? false} onchange={endTask => set({ endTask })} />
  {/if}
  <Row id="dock.dock-ipuclari">
    <button type="button" class="btn" aria-expanded={tips} onclick={() => (tips = !tips)}>{tips ? 'Kapat' : 'Oku'}</button>
  </Row>
  {#if tips}
    <div class="sub">
      <p>
        Dock'ta Başlat, arama tuşu, sabitlenen ve açık uygulamalar, bildirim alanı simgeleri, ses, saat
        ve güç düğmesi var. Güç panelinde oturumu kapat, yeniden başlat ve kapat ikinci basışta çalışır. Sığmayan bildirim alanı simgeleri "^" düğmesinin arkasında durur.
      </p>
      <p>
        Win+1…9 dock'taki o sıradaki uygulamayı açar, öne getirir ya da küçültür; Win+Shift+1…9 yeni pencere açar. Yalnız
        Windows görev çubuğu gizliyken çalışır. Açık bir uygulamanın simgesinin üstünde biraz durunca pencerelerinin
        önizlemesi açılır.
      </p>
      <p>
        Zodyvel çökse ya da zorla kapatılsa bile Windows görev çubuğu kendiliğinden geri gelir. Tepsideki Zodyvel menüsünde
        <b>Windows görev çubuğunu geri getir</b> her zaman çalışır.
      </p>
    </div>
  {/if}
</More>

<style>
  .line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px 14px;
    min-height: 40px;
    padding: 4px 0;
  }
  .line + .line {
    border-top: 1px solid var(--line);
  }
  label.line {
    cursor: pointer;
  }
  .line > span {
    flex: 1 1 180px;
    min-width: 0;
  }
  .line b {
    font-weight: 600;
  }
  .line small {
    display: block;
    color: var(--text-3);
    font-size: var(--fs-12);
  }
  p {
    margin: 0;
    color: var(--text-2);
    font-size: var(--fs-12-5);
    line-height: 1.5;
  }
  p + p {
    margin-top: 10px;
  }
</style>
