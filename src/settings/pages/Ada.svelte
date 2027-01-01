<script lang="ts">
  // Ada: nasıl açıldığı, yeri ve boyutu, kapalıyken ne gösterdiği.
  import { onMount } from 'svelte';
  import { addApp, appHue, appIcon, appLetter, isWebApp, moveApp, pickApp, removeApp } from '../../lib/apps.svelte';
  import { call, inTauri } from '../../lib/ipc';
  import { DEMO_SCREENS, missingScreen, SIZE } from '../../lib/screen';
  import { data } from '../../lib/store.svelte';
  import { themeOf } from '../../lib/theme';
  import { defaultSettings, MAX_APPS, type NotchHover, type Screen, type ScreenMode, type Settings } from '../../lib/types';
  import { go, update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import More from '../ui/More.svelte';
  import Row from '../ui/Row.svelte';
  import Seg from '../ui/Seg.svelte';

  const REVEALS = [{ id: 'hover', name: 'Üzerine gelince' }, { id: 'click', name: 'Tıklayınca' }] as const;
  const FIRST = [{ id: 'auto', name: 'Otomatik' }, { id: 'ai', name: 'Hep AI' }, { id: 'last', name: 'Son bıraktığım' }] as const;
  const HOMES = [{ id: 'ai', name: 'AI Yöneticisi' }, { id: 'welcome', name: 'Karşılama Ekranı' }] as const;
  const MODES: { id: ScreenMode; name: string }[] = [
    { id: 'primary', name: 'Birincil' },
    { id: 'fixed', name: 'Belirli ekran' },
    { id: 'cursor', name: 'İmlecin olduğu' },
  ];
  const HOVERS: { id: NotchHover; name: string }[] = [
    { id: 'peek', name: 'Biraz büyüsün' },
    { id: 'open', name: 'Doğrudan açılsın' },
    { id: 'click', name: 'Yalnız tıklayınca' },
    { id: 'mini', name: 'Mini pencere' },
  ];
  const MINIS = [
    { id: 'miniAi', row: 'ada.mini-ai' },
    { id: 'miniMusic', row: 'ada.mini-oynatici' },
    { id: 'miniTimer', row: 'ada.mini-kronometre' },
  ] as const;
  const KINDS = [
    { id: 'timer', name: 'Zodymetre' },
    { id: 'mode', name: 'Mod' },
    { id: 'ai', name: 'AI' },
    { id: 'music', name: 'Müzik' },
  ] as const;

  const island = $derived(data.settings.island);
  const look = $derived(data.settings.appearance);
  const theme = $derived(themeOf(look.layout));
  const features = $derived(data.settings.features);
  const notch = $derived(data.settings.notch ?? defaultSettings.notch);
  const ensure = (s: Settings) => (s.notch ??= structuredClone(defaultSettings.notch));
  const menuOff = $derived(features.miniMenu && !theme.dots);

  // Ekran listesi sayfa açılınca bir kez okunur; "Belirli ekran" seçilince tazelenir (ekran takılmış olabilir).
  let screens = $state<Screen[]>([]);
  async function loadScreens() {
    screens = (await call<Screen[]>('island_screens')) ?? (inTauri ? [] : DEMO_SCREENS);
  }
  onMount(() => void loadScreens());
  const missing = $derived(island.screen === 'fixed' && missingScreen(screens, island.screenId));

  function pickMode(mode: ScreenMode) {
    void update(s => {
      s.island.screen = mode;
      // İlk kez belirli ekran seçilince, kullanıcı listeden seçene kadar birincil ekran yazılır.
      if (mode === 'fixed' && !s.island.screenId) s.island.screenId = screens.find(x => x.primary)?.id ?? screens[0]?.id ?? '';
    });
    if (mode === 'fixed') void loadScreens();
  }

  /** Boyut kaydırıcısı sürüklenirken gösterilen değer (kaydedilmemiş). */
  let sizeDraft = $state<number | null>(null);

  // Site ya da elle yol ekleme. Uygulama seçici adadaki "+" ile aynı.
  const apps = $derived(data.settings.apps ?? []);
  let url = $state('');
  let label = $state('');
  let appError = $state<string | null>(null);
  async function addUrl(event: SubmitEvent) {
    event.preventDefault();
    const target = /^[a-z]+:\/\//i.test(url.trim()) || /^[a-z]:\\/i.test(url.trim()) ? url.trim() : `https://${url.trim()}`;
    appError = await addApp(target, label);
    if (!appError) url = label = '';
  }
  async function pick() {
    appError = await pickApp();
  }
</script>

<Group title="Açılma">
  <Row id="ada.nasil-acilsin">
    <Seg label="Nasıl açılsın" options={REVEALS} value={island.reveal} onpick={v => update(s => (s.island.reveal = v))} />
  </Row>
  <Row id="ada.acilinca-ne-gelsin">
    <Seg label="Açılınca ne gelsin" options={FIRST} value={island.hover} onpick={v => update(s => (s.island.hover = v))} />
  </Row>
  {#if theme.groups === 'flat' && !theme.compact}
    <!-- Yalnız sekmeli düzende (Sekmeler, Piksel); diğer temaların kendi ana ekranı var, Sade'de ana ekran yok. -->
    <Row id="ada.ilk-sekme">
      <Seg label="İlk sekme" options={HOMES} value={look.tabsHome === 'welcome' ? 'welcome' : 'ai'} onpick={v => update(s => (s.appearance.tabsHome = v))} />
    </Row>
  {/if}
  <Row id="ada.sekmeler-ve-sirasi" to="sekmeler" />
</Group>

<Group title="Yer ve boyut">
  <Row id="ada.boyut">
    <input
      class="range"
      type="range"
      min={SIZE.min}
      max={SIZE.max}
      step={SIZE.step}
      value={sizeDraft ?? island.size}
      aria-label="Ada boyutu"
      oninput={e => (sizeDraft = Number(e.currentTarget.value))}
      onchange={e => {
        // Bırakınca bir kez kaydedilir: sürüklerken her adımda ayar yazımı ve ada yeniden düzeni olmasın.
        const size = Number(e.currentTarget.value);
        sizeDraft = null;
        void update(s => (s.island.size = size));
      }}
    />
    <output>%{sizeDraft ?? island.size}</output>
  </Row>
  <Row id="ada.hangi-ekranda">
    <Seg label="Hangi ekranda" options={MODES} value={island.screen} onpick={pickMode} />
  </Row>
  {#if island.screen === 'fixed'}
    <Row id="ada.ekran" text={missing ? '' : undefined}>
      {#snippet below()}
        {#if missing}<span class="warn">Seçilen ekran şu an bağlı değil; ada birincil ekranda. Ekran takılınca oraya döner.</span>{/if}
      {/snippet}
      <select
        class="pick"
        aria-label="Ekran"
        value={island.screenId}
        onchange={e => {
          const id = e.currentTarget.value;
          void update(s => (s.island.screenId = id));
        }}
      >
        {#if missing}<option value={island.screenId}>Bağlı olmayan ekran</option>{/if}
        {#each screens as screen (screen.id)}
          <option value={screen.id}>{screen.label}{screen.primary ? ' (birincil)' : ''}</option>
        {/each}
      </select>
    </Row>
  {/if}
</Group>

<Group title="Kapalıyken">
  <Row id="ada.yalniz-zody" checked={notch.minimal ?? false} onchange={v => update(s => (ensure(s).minimal = v))} />
  {#if !notch.minimal}
    <Row id="ada.hep-gorunsun" checked={notch.live} onchange={v => update(s => (ensure(s).live = v))} />
    <Row id="ada.fare-ustune-gelince">
      <select
        class="pick"
        aria-label="Fare üstüne gelince"
        value={notch.hover}
        onchange={e => {
          const hover = e.currentTarget.value as NotchHover;
          void update(s => (ensure(s).hover = hover));
        }}
      >
        {#each HOVERS as h (h.id)}<option value={h.id}>{h.name}</option>{/each}
      </select>
    </Row>
    {#if notch.hover === 'mini'}
      {#each MINIS as m (m.id)}
        <Row id={m.row} checked={notch[m.id] ?? true} onchange={v => update(s => (ensure(s)[m.id] = v))} />
      {/each}
    {/if}
    {#if notch.live}
      <Row id="ada.yaninda-ne-dursun">
        <span class="chips" role="group" aria-label="Yanında ne dursun">
          {#each KINDS as k (k.id)}
            <button type="button" aria-pressed={notch[k.id]} onclick={() => update(s => (ensure(s)[k.id] = !notch[k.id]))}>{k.name}</button>
          {/each}
        </span>
      </Row>
    {/if}
  {/if}
</Group>

<Group title="Küçük işaretler">
  <Row id="ada.mikrofon-ve-kamera-noktasi" checked={island.privacyDot !== false} onchange={v => update(s => (s.island.privacyDot = v))} />
  <Row id="ada.ses-tuslarinda-zody" checked={island.volumeOsd} onchange={v => update(s => (s.island.volumeOsd = v))} />
</Group>

<More page="ada">
  <Row id="ada.acilma-gecikmesi">
    <input
      class="range"
      type="range"
      min="60"
      max="600"
      step="20"
      value={island.hoverDelayMs}
      aria-label="Açılma gecikmesi"
      onchange={e => {
        const ms = Number(e.currentTarget.value);
        void update(s => (s.island.hoverDelayMs = ms));
      }}
    />
    <output>{island.hoverDelayMs} ms</output>
  </Row>
  <Row id="ada.bos-yere-tiklayinca-buyut" checked={island.barOpen} onchange={v => update(s => (s.island.barOpen = v))} />
  <Row id="ada.en-son-hareketli-bolumde-ac" checked={features.recentTab} onchange={v => update(s => (s.features.recentTab = v))} />
  <Row id="ada.karsilamada-mini-menu" text={menuOff ? '' : undefined} checked={features.miniMenu} onchange={v => update(s => (s.features.miniMenu = v))}>
    {#snippet below()}
      {#if menuOff}<span class="warn">Yalnız Zody temasında. <button type="button" class="link" onclick={() => go('gorunum', 'gorunum.tema')}>Görünüm</button></span>{/if}
    {/snippet}
  </Row>
  <Row id="ada.once-zody-selam-versin" checked={island.peek} onchange={v => update(s => (s.island.peek = v))} />
  <Row id="ada.acilista-selam" checked={island.greet} onchange={v => update(s => (s.island.greet = v))} />
  <Row id="ada.ses-cubuklari-oynasin" checked={island.eqAnim !== false} onchange={v => update(s => (s.island.eqAnim = v))} />
  <Row id="ada.ust-cubuktaki-uygulamalar" />
  <div class="sub apps">
    {#each apps as app, i (app.id)}
      {@const icon = appIcon(app)}
      <div class="app">
        <span class="face" style:--hue={appHue(app)} class:img={!!icon}>
          {#if icon}<img src={icon} alt="" />{:else if isWebApp(app)}🌐{:else}{appLetter(app)}{/if}
        </span>
        <span class="who"><b>{app.name}</b><small>{app.target}</small></span>
        <span class="acts">
          <button type="button" class="btn" disabled={i === 0} aria-label="Yukarı taşı" onclick={() => moveApp(app.id, -1)}>↑</button>
          <button type="button" class="btn" disabled={i === apps.length - 1} aria-label="Aşağı taşı" onclick={() => moveApp(app.id, 1)}>↓</button>
          <button type="button" class="btn" onclick={() => removeApp(app.id)}>Kaldır</button>
        </span>
      </div>
    {/each}
    {#if apps.length < MAX_APPS}
      <form onsubmit={addUrl}>
        <input type="text" class="tf site" placeholder="Site adresi (ör. mail.google.com)" bind:value={url} aria-label="Site adresi" />
        <input type="text" class="tf name" placeholder="Ad (isteğe bağlı)" bind:value={label} aria-label="Kısayol adı" />
        <button class="btn primary" type="submit" disabled={!url.trim()}>Ekle</button>
        <button class="btn" type="button" onclick={pick}>Uygulama seç…</button>
      </form>
    {/if}
    {#if appError}<span class="err" role="status">{appError}</span>{/if}
  </div>
</More>

<style>
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .chips button {
    min-height: 30px;
    padding: 4px 13px;
    border-radius: 99px;
    background: var(--surface-2);
    color: var(--text-3);
    font-size: var(--fs-13);
  }
  .chips button:hover {
    background: var(--surface-3);
  }
  .chips [aria-pressed='true'] {
    background: color-mix(in srgb, var(--accent) 26%, var(--surface));
    color: var(--text);
  }
  .apps {
    display: grid;
    gap: 10px;
  }
  .app,
  .acts,
  form {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .face {
    flex: none;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 9px;
    background: hsl(var(--hue) 55% 42%);
    color: #fff;
    font-weight: 650;
  }
  .face.img {
    background: var(--surface-2);
  }
  .face img {
    width: 22px;
    height: 22px;
  }
  .who {
    flex: 1 1 150px;
    min-width: 0;
  }
  .who b,
  .who small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .who b {
    font-weight: 600;
  }
  .who small {
    color: var(--text-3);
    font-size: var(--fs-12);
  }
  form .site {
    flex: 2 1 200px;
    max-width: none;
  }
  form .name {
    flex: 1 1 130px;
  }
</style>
