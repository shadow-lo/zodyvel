<script lang="ts">
  // Dock (D1): Windows görev çubuğunun yerine ekranın altında Zodyvel çubuğu. Varsayılan kapalı. Ayar kendi
  // dosyasında (dock.json) durur; Windows çubuğu her durumda tepsi menüsünden geri getirilebilir.
  import { onMount } from 'svelte';
  import Icon from '../Icon.svelte';
  import { data } from '../../lib/store.svelte';
  import { go, update } from '../state.svelte';
  import { panelLookOf, type PanelLook } from '../../dock/panel-kind';
  import { dockLook, type DockTheme } from '../../dock/pixel-dock';
  import { PIXEL_TONES, pixelToneById } from '../../lib/pixel';
  import { missingTiles } from '../../dock/tile-view';
  import { TILE_IDS, TILES, type Looks, type TileId } from '../../dock/tiles';
  import { call, callOrThrow, on } from '../../lib/ipc';

  type AutoHide = 'off' | 'maximized' | 'always';
  type Screens = 'primary' | 'all';
  type Style = 'pill' | 'islands' | 'corners' | 'bar';
  type DockPrefs = {
    enabled: boolean;
    keepWindowsBar: boolean;
    autoHide: AutoHide;
    screens: Screens;
    style: Style;
    screenWindows: boolean;
    size: 'large' | 'compact';
    widgets: TileId[];
    looks: Looks;
    zodyHere: boolean;
    searchButton: boolean;
    theme: DockTheme;
    panel: PanelLook;
    endTask: boolean;
  };
  type DockState = { prefs: DockPrefs; taskbarHidden: boolean; error: string | null };

  let dock = $state<DockState>({
    prefs: { enabled: false, keepWindowsBar: false, autoHide: 'off', screens: 'primary', style: 'pill', screenWindows: false, size: 'large', widgets: [], looks: {}, zodyHere: false, searchButton: true, theme: 'same', panel: 'filled', endTask: false },
    taskbarHidden: false,
    error: null,
  });
  const weatherCity = $derived(data.settings.features.widgetWeather ? data.settings.features.weatherCity : '');
  const pixel = $derived(dockLook(dock.prefs.theme, data.settings.appearance.layout).pixel);
  let busy = $state(false);
  let imported = $state<string | null>(null);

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

<header class="page-head">
  <h1>Dock</h1>
  <p>Windows görev çubuğunun yerine ekranın altında Zodyvel'in kendi çubuğu. Kapatınca Windows çubuğu olduğu gibi geri gelir.</p>
</header>

<section class="group">
  <label class="row" class:disabled={busy}>
    <span class="ic"><Icon name="pc" /></span>
    <span class="tx">
      <b>Dock'u kullan <span class="try">Deneme</span></b>
      <small>
        {#if !dock.prefs.enabled}
          Kapalı gelir, istersen denemek için aç. Kapalıyken Zodyvel görev çubuğuna dokunmaz, ek pencere ya da süreç çalışmaz.
        {:else if dock.taskbarHidden}
          Açık. Windows görev çubuğu gizli; ayarın kaydedildi, kapatınca aynen geri yazılır.
        {:else}
          Açık. Windows görev çubuğu yerinde duruyor.
        {/if}
      </small>
      {#if dock.error}<span class="warn">{dock.error}</span>{/if}
    </span>
    <input class="switch" type="checkbox" role="switch" disabled={busy} checked={dock.prefs.enabled} onchange={e => set({ enabled: e.currentTarget.checked })} />
  </label>

  <label class="row" class:disabled={busy || !dock.prefs.enabled}>
    <span class="ic"><Icon name="motion" /></span>
    <span class="tx">
      <b>Windows görev çubuğunu gizleme</b>
      <small>Önizleme: dock, Windows çubuğunun üstünde durur. Denemek için güvenli yol.</small>
    </span>
    <input
      class="switch"
      type="checkbox"
      role="switch"
      disabled={busy || !dock.prefs.enabled}
      checked={dock.prefs.keepWindowsBar}
      onchange={e => set({ keepWindowsBar: e.currentTarget.checked })}
    />
  </label>

  <label class="row" class:disabled={busy || !dock.prefs.enabled}>
    <span class="ic"><Icon name="pc" /></span>
    <span class="tx">
      <b>Ekranlar</b>
      <small>
        Birden çok ekranda dock her ekranın altında ayrı durur, hepsinde aynı uygulamalar görünür. Yalnız ana ekranda
        seçiliyken diğer ekranların Windows çubuğuna dokunulmaz.
      </small>
    </span>
    <select
      class="pick"
      aria-label="Ekranlar"
      disabled={busy || !dock.prefs.enabled}
      value={dock.prefs.screens}
      onchange={e => set({ screens: e.currentTarget.value as Screens })}
    >
      <option value="primary">Yalnız ana ekran</option>
      <option value="all">Tüm ekranlar</option>
    </select>
  </label>

  <label class="row" class:disabled={busy || !dock.prefs.enabled || dock.prefs.screens !== 'all'}>
    <span class="ic"><Icon name="grid" /></span>
    <span class="tx">
      <b>Her ekranda yalnız o ekranın pencerelerini göster</b>
      <small>
        Tüm ekranlar seçiliyken her dock yalnız kendi ekranındaki açık pencereleri gösterir; sabitler her dock'ta durur.
        Win+1…9 öndeki pencerenin ekranındaki dock'a göre çalışır.
      </small>
    </span>
    <input
      class="switch"
      type="checkbox"
      role="switch"
      disabled={busy || !dock.prefs.enabled || dock.prefs.screens !== 'all'}
      checked={dock.prefs.screenWindows ?? false}
      onchange={e => set({ screenWindows: e.currentTarget.checked })}
    />
  </label>

  <label class="row" class:disabled={busy || !dock.prefs.enabled}>
    <span class="ic"><Icon name="pc" /></span>
    <span class="tx">
      <b>Sağ tıkta "Görevi sonlandır"</b>
      <small>
        Açık bir uygulamaya sağ tıklayınca menünün en altında durur; uygulamayı bütün pencereleriyle, sormadan hemen
        kapatır. Kaydedilmemiş iş kaybolur.
      </small>
    </span>
    <input
      class="switch"
      type="checkbox"
      role="switch"
      disabled={busy || !dock.prefs.enabled}
      checked={dock.prefs.endTask ?? false}
      onchange={e => set({ endTask: e.currentTarget.checked })}
    />
  </label>
</section>

<section class="group">
  <h3>Görünüm</h3>
  <label class="row" class:disabled={busy || !dock.prefs.enabled}>
    <span class="ic"><Icon name="palette" /></span>
    <span class="tx">
      <b>Görünüm</b>
      <small>
        Kapsül: hepsi ortada tek yüzen parçada. Üç ada: solda Başlat, ortada uygulamalar, sağda widget'lar ve saat
        ayrı parçalarda. Köşeler: widget'lar sol köşede, uygulamalar ortada, Başlat, saat ve güç sağ köşede. Üçü de
        masaüstünde hep görünür; bir uygulama büyütülmüş ya da tam ekransa alta gizlenir, fareyi ekranın altına
        götürünce çıkar. Çubuk: Windows görev çubuğu gibi soldan sağa düz bant; hep görünür, uygulamalar üstünde
        biter. Renkler temadan gelir.
      </small>
    </span>
    <select
      class="pick"
      aria-label="Görünüm"
      disabled={busy || !dock.prefs.enabled}
      value={dock.prefs.style ?? 'pill'}
      onchange={e => set({ style: e.currentTarget.value as Style })}
    >
      <option value="pill">Kapsül</option>
      <option value="islands">Üç ada</option>
      <option value="corners">Köşeler</option>
      <option value="bar">Çubuk</option>
    </select>
  </label>

  <label class="row" class:disabled={busy || !dock.prefs.enabled}>
    <span class="ic"><Icon name="palette" /></span>
    <span class="tx">
      <b>Tema</b>
      <small>
        Adayla aynı: ada Piksel temasındayken Dock da küçük karelerden çizilir. Sade ve Piksel, ada hangi temada olursa
        olsun Dock'un görünümünü sabitler. Boyu ve yeri değişmez.
      </small>
    </span>
    <select
      class="pick"
      aria-label="Tema"
      disabled={busy || !dock.prefs.enabled}
      value={dock.prefs.theme ?? 'same'}
      onchange={e => set({ theme: e.currentTarget.value as DockTheme })}
    >
      <option value="same">Adayla aynı</option>
      <option value="plain">Sade</option>
      <option value="pixel">Piksel</option>
    </select>
  </label>

  <label class="row" class:disabled={busy || !dock.prefs.enabled}>
    <span class="ic"><Icon name="grid" /></span>
    <span class="tx">
      <b>Widget panelleri</b>
      <small>
        Dock'taki bir widget'a basınca üstünde açılan panelin görünümü. Dolgulu: kapak, grafik ya da dolgu panelin üstünü
        kaplar. Kartlı: her bölüm ayrı karttır.
      </small>
    </span>
    <select
      class="pick"
      aria-label="Widget panelleri"
      disabled={busy || !dock.prefs.enabled}
      value={panelLookOf(dock.prefs.panel)}
      onchange={e => set({ panel: panelLookOf(e.currentTarget.value) })}
    >
      <option value="filled">Dolgulu</option>
      <option value="cards">Kartlı</option>
    </select>
  </label>

  {#if pixel}
    <label class="row" class:disabled={busy || !dock.prefs.enabled}>
      <span class="ic"><Icon name="palette" /></span>
      <span class="tx">
        <b>Piksel rengi</b>
        <small>Adanın Piksel temasıyla ortak. Kış'ta köşelerde kar durur, fare Dock'a gelince kısa süre kar yağar.</small>
      </span>
      <select
        class="pick"
        aria-label="Piksel rengi"
        disabled={busy || !dock.prefs.enabled}
        value={pixelToneById(data.settings.appearance.pixelTone).id}
        onchange={e => {
          const id = pixelToneById(e.currentTarget.value).id;
          void update(n => (n.appearance.pixelTone = id));
        }}
      >
        {#each PIXEL_TONES as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
      </select>
    </label>
  {/if}

  <label class="row" class:disabled={busy || !dock.prefs.enabled}>
    <span class="ic"><Icon name="grid" /></span>
    <span class="tx">
      <b>Boy</b>
      <small>
        Büyük: büyük simgeler ve geniş widget'lar. Küçük: Windows görev çubuğu kadar, widget'lar dar. Çubuk görünümünde
        büyük boy ekranın altından biraz daha yer alır.
      </small>
    </span>
    <select
      class="pick"
      aria-label="Boy"
      disabled={busy || !dock.prefs.enabled}
      value={dock.prefs.size ?? 'large'}
      onchange={e => set({ size: e.currentTarget.value as DockPrefs['size'] })}
    >
      <option value="large">Büyük</option>
      <option value="compact">Küçük</option>
    </select>
  </label>

  <label class="row" class:disabled={busy || !dock.prefs.enabled}>
    <span class="ic"><Icon name="spark" /></span>
    <span class="tx">
      <b>Zody'yi Dock'ta aç</b>
      <small>
        Ada, Dock'taki Zody'nin yanında açılır; ekranın üstündeki Zody gizlenir. Bildirimler ve ses göstergesi de orada
        çıkar. Dock kapalıyken ada yine üstte durur.
      </small>
    </span>
    <input
      class="switch"
      type="checkbox"
      role="switch"
      disabled={busy || !dock.prefs.enabled}
      checked={dock.prefs.zodyHere ?? false}
      onchange={e => set({ zodyHere: e.currentTarget.checked })}
    />
  </label>

  <label class="row" class:disabled={busy || !dock.prefs.enabled}>
    <span class="ic"><Icon name="grid" /></span>
    <span class="tx">
      <b>Arama tuşu</b>
      <small>
        Başlat'ın yanındaki büyüteç, aramayı adada açar. "Arama çubuğu" özelliği kapalıysa ilk basışta açılır. Kapatınca
        tuş Dock'tan kalkar{data.settings.shortcuts.search ? `; ${data.settings.shortcuts.search} kısayolu etkilenmez` : ''}.
      </small>
    </span>
    <input
      class="switch"
      type="checkbox"
      role="switch"
      disabled={busy || !dock.prefs.enabled}
      checked={dock.prefs.searchButton ?? true}
      onchange={e => set({ searchButton: e.currentTarget.checked })}
    />
  </label>
</section>

<section class="group">
  <h3>Dock widget'ları</h3>
  <p class="note">Uygulama simgeleri hep önceliklidir: yer azalınca widget'lar önce daralır, o da yetmezse gizlenir. Küçük boyda hepsi dar çizilir.</p>
  <div class="row" class:disabled={busy || !dock.prefs.enabled}>
    <span class="ic"><Icon name="spark" /></span>
    <span class="tx">
      <b>Dock'u düzenle</b>
      <small>Karoları dock'un üstünde sürükleyerek sırala, daralt, kaldır ya da ekle. Bir karoya sağ tıklayınca da açılır; Esc ile biter.</small>
    </span>
    <button class="btn" disabled={busy || !dock.prefs.enabled} onclick={() => call('widgets_edit', { target: 'dock', on: true })}>Düzenle</button>
  </div>
  {#each TILE_IDS as id (id)}
    <label class="row" class:disabled={busy || !dock.prefs.enabled}>
      <span class="tx">
        <b>{TILES[id].name}</b>
        {#if missing[id]}<small>{missing[id]}</small>{/if}
      </span>
      <input
        class="switch"
        type="checkbox"
        role="switch"
        disabled={busy || !dock.prefs.enabled}
        checked={dock.prefs.widgets.includes(id)}
        onchange={e => toggleTile(id, e.currentTarget.checked)}
      />
    </label>
  {/each}
</section>

<section class="group">
  <h3>Takvim panelinde hava</h3>
  <div class="row">
    <span class="ic"><Icon name="today" /></span>
    <span class="tx">
      <b>Hava kartı</b>
      <small>
        {#if weatherCity}Saate tıklayınca açılan panelde {weatherCity} için hava görünür.{:else}Hava durumu modülü kapalı ya da şehir seçilmedi; panelde hava görünmez, istek gitmez.{/if}
      </small>
    </span>
    <button class="btn" onclick={() => go('ozellikler')}>Hava durumu</button>
  </div>
</section>

<section class="group">
  <h3>Sabitler</h3>
  <div class="row">
    <span class="ic"><Icon name="grid" /></span>
    <span class="tx">
      <b>Windows'tan içe aktar</b>
      <small>
        Windows görev çubuğundaki sabitler bir kez eklenir. Liste dock, Sabitler sekmesi ve üst çubukla ortak, en çok 12.
        Dock'ta sürükleyerek sırala, yukarı çekip bırakarak ya da sağ tıklayarak çıkar, bir programı dock'a bırakarak sabitle.
      </small>
      {#if imported}<span class="warn">{imported}</span>{/if}
    </span>
    <button class="btn" disabled={busy} onclick={importPins}>İçe aktar</button>
  </div>
</section>

<section class="group">
  <h3>Bilmen gerekenler</h3>
  <p class="note">
    Dock'ta Başlat, arama tuşu, sabitlenen ve açık uygulamalar, bildirim alanı simgeleri, ses, saat
    ve güç düğmesi var. Güç panelinde oturumu kapat, yeniden başlat ve kapat ikinci basışta çalışır. Sığmayan bildirim alanı simgeleri "^" düğmesinin arkasında durur.
  </p>
  <p class="note">
    Win+1…9 dock'taki o sıradaki uygulamayı açar, öne getirir ya da küçültür; Win+Shift+1…9 yeni pencere açar. Yalnız
    Windows görev çubuğu gizliyken çalışır. Açık bir uygulamanın simgesinin üstünde biraz durunca pencerelerinin
    önizlemesi açılır.
  </p>
  <p class="note">
    Zodyvel çökse ya da zorla kapatılsa bile Windows görev çubuğu kendiliğinden geri gelir. Tepsideki Zodyvel menüsünde
    <b>Windows görev çubuğunu geri getir</b> her zaman çalışır.
  </p>
</section>

<style>
  .try {
    margin-left: 6px;
    padding: 1px 8px;
    border-radius: 8px;
    background: color-mix(in oklab, var(--accent) 18%, transparent);
    color: var(--accent-soft);
    font-size: 11px;
    font-weight: 600;
  }
  .note {
    margin: 0;
    padding: 0 16px 10px;
    color: var(--text-2);
    font-size: var(--fs-12, 12px);
    line-height: 1.5;
  }
</style>
