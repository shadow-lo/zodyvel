<script lang="ts">
  // Özellikler: modüllerin içindeki küçük eklemeler tek tek açılıp kapanır. Kapalı özellik veri okumaz,
  // olay dinlemez ve adada yer kaplamaz. Yeni her özellik buraya bir satır olarak eklenir.
  import { onMount, untrack } from 'svelte';
  import { call, callOrThrow, inTauri } from '../../lib/ipc';
  import { data } from '../../lib/store.svelte';
  import { defaultFeatures, type Features, type SetupPreview, type StatusInspection } from '../../lib/types';
  import Icon from '../Icon.svelte';
  import SiteWatch from '../SiteWatch.svelte';
  import { go, update } from '../state.svelte';
  import { themeOf } from '../../lib/theme';
  import type { FeaturePart } from '../pages';

  // Denetim Merkezi: sayfa parça parça, konusunun üst sayfasında çizilir (pages.ts BLOCKS). Parça yoksa hepsi.
  let { part }: { part?: FeaturePart } = $props();
  const show = (p: FeaturePart) => !part || part === p;

  const f = $derived(data.settings.features);
  const flashOff = $derived(!data.settings.island.flash);
  const pcOff = $derived(!data.settings.modules.system);
  const agentsOff = $derived(!data.settings.modules.agents);
  const musicOff = $derived(!data.settings.modules.music);
  const todayOff = $derived(!data.settings.modules.today);
  const modesOff = $derived(!data.settings.modules.modes);
  const classic = $derived(data.settings.appearance.look !== 'new');
  const changed = $derived(JSON.stringify(f) !== JSON.stringify(defaultFeatures()));

  // Sistem pili var mı: sayfa açılınca bir kez sorulur. Yoksa (masaüstü) Pil bölümü ve "Pildeyken de" hiç çizilmez.
  let hasBattery = $state(!inTauri);
  onMount(() => {
    if (inTauri && (show('diger') || show('claude'))) void call<boolean>('power_present').then(p => (hasBattery = p ?? false));
  });

  // Adada aramalar (Rust: calls). Kapalıyken hiçbir uygulama izlenmez.
  const calls = $derived(data.settings.calls ?? { on: false, discord: true, whatsapp: true });
  const setCalls = (key: 'on' | 'discord' | 'whatsapp', on: boolean) => update(s => (s.calls = { on: false, discord: true, whatsapp: true, ...s.calls, [key]: on }));

  // Adada mesaj kartları (Rust: win_notes). İzin yalnız anahtar açılınca ya da düğmeyle istenir.
  type Access = 'allowed' | 'denied' | 'unspecified';
  const messages = $derived(data.settings.messages ?? { on: false, discord: true, whatsapp: true, hideText: false });
  let access = $state<Access | null>(null);
  let asking = $state(false);
  async function askAccess() {
    asking = true;
    access = (await call<Access>('notifs_request_access')) ?? access;
    asking = false;
  }
  async function setMessages(key: 'on' | 'discord' | 'whatsapp' | 'hideText', on: boolean) {
    await update(s => (s.messages = { on: false, discord: true, whatsapp: true, hideText: false, ...s.messages, [key]: on }));
    if (key === 'on' && on) await askAccess();
  }
  /** İzin Windows Ayarları'ndan verilmiş olabilir: o zaman istek soru sormadan dinlemeyi başlatır. */
  async function readAccess() {
    if (!messages.on || asking) return;
    const now = (await call<Access>('notifs_status')) ?? null;
    if (now === 'allowed' && access !== null && access !== 'allowed') return void askAccess();
    if (!asking) access = now;
  }
  const messagesOn = $derived(messages.on);
  $effect(() => {
    if (messagesOn && show('ada')) untrack(() => void readAccess());
  });

  const set = <K extends keyof Features>(key: K, value: Features[K]) => update(s => (s.features[key] = value));

  // W6: hava durumu şehri. Yazılan ad yalnız "Kaydet"te bir kez Open-Meteo'ya gider (koordinatı çözmek için);
  // sonuç yuvarlanıp ayara yazılır. Konum izni istenmez.
  let cityDraft = $state('');
  let cityBusy = $state(false);
  let cityMsg = $state<{ ok: boolean; text: string } | null>(null);
  $effect(() => {
    cityDraft = f.weatherCity;
  });
  async function saveCity() {
    const name = cityDraft.trim();
    if (!name || cityBusy) return;
    cityBusy = true;
    cityMsg = null;
    try {
      const label = await callOrThrow<string>('weather_set_city', { city: name });
      cityMsg = { ok: true, text: `Seçildi: ${label}` };
    } catch (e) {
      cityMsg = { ok: false, text: String(e) };
    } finally {
      cityBusy = false;
    }
  }

  // Plan limiti: AI aracı durum satırı köprüsü. Ayar dosyası yalnız önizleme ve "Uygula" ile değişir.
  let status = $state<StatusInspection | null>(null);
  let preview = $state<SetupPreview | null>(null);
  let busy = $state(false);
  let limitError = $state<string | null>(null);
  let limitNotice = $state<string | null>(null);
  onMount(() => {
    if (inTauri && show('claude')) void call<StatusInspection>('statusline_inspect').then(s => (status = s ?? null));
  });

  // Z7: 2. hesap (ayrı AI aracı klasörü). Köprü o klasörün settings.json'una da aynı önizleme/Uygula ile kurulur.
  const lp = $derived(data.settings.limits ?? { first: '', second: '', secondDir: '' });
  let status2 = $state<StatusInspection | null>(null);
  /** Önizlemenin hedefi: '' varsayılan klasör, değilse 2. hesabın klasörü. */
  let previewDir = $state('');
  let dirDraft = $state('');
  $effect(() => {
    dirDraft = lp.secondDir;
  });
  async function inspectSecond() {
    status2 = inTauri && lp.secondDir ? ((await call<StatusInspection>('statusline_inspect', { dir: lp.secondDir })) ?? null) : null;
  }
  onMount(() => {
    if (show('claude')) void inspectSecond();
  });
  const setLimits = (key: 'first' | 'second' | 'secondDir', value: string) =>
    update(s => (s.limits = { ...(s.limits ?? { first: '', second: '', secondDir: '' }), [key]: value.trim() }));
  async function saveDir() {
    if (dirDraft.trim() === lp.secondDir) return;
    preview = null;
    await setLimits('secondDir', dirDraft);
    await inspectSecond();
  }
  async function prepare(action: 'install' | 'remove', dir = '') {
    busy = true;
    limitError = limitNotice = null;
    try {
      previewDir = dir;
      preview = await callOrThrow<SetupPreview>('statusline_prepare', dir ? { action, dir } : { action });
    } catch (e) {
      limitError = String(e);
    } finally {
      busy = false;
    }
  }

  async function apply() {
    if (!preview) return;
    busy = true;
    limitError = null;
    try {
      await callOrThrow('connections_apply', { id: preview.id });
      status = (await call<StatusInspection>('statusline_inspect')) ?? null;
      await inspectSecond();
      const done = previewDir ? status2 : status;
      limitNotice = done?.installed
        ? 'Kaydedildi. Claude Code değişikliği kendiliğinden algılar; limit, oturumdaki ilk yanıttan sonra görünür.'
        : 'Durum satırı eski hâline döndü.';
      preview = null;
    } catch (e) {
      limitError = String(e);
    } finally {
      busy = false;
    }
  }

  function toggleLimit(on: boolean) {
    set('planLimit', on);
    preview = null;
    limitNotice = null;
    // Açılınca köprü kurulu değilse önizleme hemen gösterilir.
    if (on && status && !status.installed && !status.error) void prepare('install');
  }
  const MINUTES = [5, 10, 20] as const;
  const NUDGE_EVERY = [
    [60, '1 sa'],
    [120, '2 sa'],
    [240, '4 sa'],
  ] as const;
  const WATER_EVERY = [
    [60, '1 sa'],
    [90, '1,5 sa'],
    [120, '2 sa'],
  ] as const;
  const WATER_GOALS = [6, 8, 10, 12] as const;
  const hours = (a: number, b: number) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
  const clock = (h: number) => `${String(h % 24).padStart(2, '0')}:00`;
  const LIMIT_MODES = [
    ['off', 'Kapalı'],
    ['ask', 'Sor'],
    ['auto', 'Otomatik'],
  ] as const;
</script>

<svelte:window onfocus={() => show('ada') && void readAccess()} />

{#if !part}
<header class="page-head">
  <h1>Özellikler</h1>
  <p>Her ek özellik ayrı ayrı açılıp kapanır. Kapalı bir özellik hiçbir veri okumaz, bildirim göstermez ve adada yer kaplamaz.</p>
</header>
{/if}

{#if show('ada')}
<section class="group">
  <h3>Ada</h3>
  <label class="row">
    <span class="ic"><Icon name="island" /></span>
    <span class="tx">
      <b>En son hareketli bölümde aç</b>
      <small>Ada açılırken en son bir şey olan bölüm gelir: biten ya da değişen Claude oturumu, yeni mail veya kırılan CI, çalmaya başlayan şarkı, dolan zamanlayıcı. Bekleyen onay her zaman önce gelir; kapalıyken müzik çalıyorsa müzik, değilse AI açılır. Ada › Üzerine gelince “Son bıraktığım” seçiliyse o geçerlidir.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.recentTab} onchange={e => set('recentTab', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="grid" /></span>
    <span class="tx">
      <b>Karşılamada mini menü</b>
      <small>Üzerine gelince ilk ekran küçük bir menü olur: solda o an öne çıkan (çalışan oturum, okunmamış mail ya da Zody), sağda Mail, GitHub ve her Claude oturumu ayrı karo; her oturumun yanında kendi küçük Zody Dots'u. Karoya bir kez dokunmak sola getirir, ikinci dokunuş açar. Onay kartı ve müzik şeridi aynen kalır.</small>
      {#if f.miniMenu && !themeOf(data.settings.appearance.layout).dots}
        <span class="warn">Yalnız Zody temasında. <button class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.miniMenu} onchange={e => set('miniMenu', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="spark" /></span>
    <span class="tx">
      <b>Zody ile konuş</b>
      <small>Üst çubuğun en sağında Zody sekmesi: Zody'ye yazarak komut verirsin ("25 dk zamanlayıcı", "müziği durdur", "yarın 10'da toplantı ekle", "Claude ne yapıyor?"). Şimdilik kurallarla anlar, internete çıkmaz. Takvime ekleme, Wi-Fi/Bluetooth gibi işler önce onay kartı gösterir; onayı yalnız düğme verir.</small>
      {#if f.zodyChat && classic}
        <span class="warn">Yalnız Yeni görünümde. <button class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.zodyChat} onchange={e => set('zodyChat', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="island" /></span>
    <span class="tx">
      <b>Aramalar</b>
      <small>Discord ya da WhatsApp araması sürerken adanın yanında küçük bir hap çıkar: mikrofonu aç ya da kapat, süreyi gör, uygulamayı öne getir. Discord'da sağırlaştırma ve ayrılma da var. Zodyvel sesi dinlemez, ekrandaki mesajları okumaz, kimle konuştuğunu kaydetmez. Discord düğmeleri şimdilik yalnız Discord Türkçeyken çalışır.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={calls.on} onchange={e => setCalls('on', e.currentTarget.checked)} />
  </label>
  {#if calls.on}
    <label class="row">
      <span class="ic"></span>
      <span class="tx"><b>Discord aramaları</b></span>
      <input class="switch" type="checkbox" role="switch" checked={calls.discord} onchange={e => setCalls('discord', e.currentTarget.checked)} />
    </label>
    <label class="row">
      <span class="ic"></span>
      <span class="tx"><b>WhatsApp aramaları</b></span>
      <input class="switch" type="checkbox" role="switch" checked={calls.whatsapp} onchange={e => setCalls('whatsapp', e.currentTarget.checked)} />
    </label>
  {/if}
  <label class="row">
    <span class="ic"><Icon name="bell" /></span>
    <span class="tx">
      <b>Mesajlar</b>
      <small>Discord ya da WhatsApp'tan mesaj gelince adada kısa bir kart çıkar; basınca uygulama açılır. Yazılar kaydedilmez, dışarı gitmez. Rahatsız etme açıkken ve tam ekranda çıkmaz. Uygulamanın Windows bildirimleri açık olmalı.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={messages.on} onchange={e => setMessages('on', e.currentTarget.checked)} />
  </label>
  {#if messages.on}
    {#if access !== null && access !== 'allowed'}
      <div class="row">
        <span class="ic"><Icon name="info" /></span>
        <span class="tx">
          <b>Windows izni gerekiyor</b>
          <small>{access === 'denied' ? 'İzin verilmemiş. Windows Ayarları › Gizlilik ve güvenlik › Bildirimler sayfasından açabilirsin.' : 'Windows, bildirimleri okumak için sana sorar. İzin vermezsen hiçbir şey okunmaz.'}</small>
        </span>
        <button class="btn" disabled={asking} onclick={askAccess}>{asking ? 'Bekleniyor…' : 'İzin iste'}</button>
      </div>
    {/if}
    <label class="row">
      <span class="ic"></span>
      <span class="tx"><b>Discord mesajları</b></span>
      <input class="switch" type="checkbox" role="switch" checked={messages.discord} onchange={e => setMessages('discord', e.currentTarget.checked)} />
    </label>
    <label class="row">
      <span class="ic"></span>
      <span class="tx"><b>WhatsApp mesajları</b></span>
      <input class="switch" type="checkbox" role="switch" checked={messages.whatsapp} onchange={e => setMessages('whatsapp', e.currentTarget.checked)} />
    </label>
    <label class="row">
      <span class="ic"></span>
      <span class="tx"><b>Metni gizle</b><small>Kartta yalnız gönderenin adı yazar.</small></span>
      <input class="switch" type="checkbox" role="switch" checked={messages.hideText} onchange={e => setMessages('hideText', e.currentTarget.checked)} />
    </label>
  {/if}
</section>
{/if}

{#if show('uyari')}
<section class="group">
  <h3>AI uyarıları</h3>
  <label class="row">
    <span class="ic"><Icon name="spark" /></span>
    <span class="tx">
      <b>Diğer oturum göz atması</b>
      <small>Ada açıkken başka bir oturum bitince ya da hata verince 2 sn adı ve rengi görünür, sonra kaldığın yer kalır.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.otherGlance} onchange={e => set('otherGlance', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="spark" /></span>
    <span class="tx">
      <b>Bitti özeti</b>
      <small>“Bitti” bildiriminde turun ne kadar sürdüğü ve kaç dosyanın değiştiği yazar: “Bitti · 4 dk 12 sn”, “Claude · Demo · 3 dosya”.</small>
      {#if flashOff && f.doneSummary}
        <span class="warn">Bitti bildirimi kapalı; özet görünmez. <button class="link" onclick={() => go('bildirim')}>Bildirimler</button></span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.doneSummary} onchange={e => set('doneSummary', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="spark" /></span>
    <span class="tx">
      <b>Zody'nin dili</b>
      <small>Bildirimler Zody'nin kısa, sıcak cümleleriyle gelir: “Bitti! 🎉”, “Bir onayına ihtiyacım var”. Araç, proje ve süre alt satırda kalır. Kapalıyken sade başlıklar.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.warmNotices} onchange={e => set('warmNotices', e.currentTarget.checked)} />
  </label>
  <div class="row">
    <span class="ic"><Icon name="spark" /></span>
    <label class="tx" for="nudges">
      <b>Zody'den dürtmeler</b>
      <small>Gün içinde biten işlere göre küçük bir moral notu: “Bugün 3 iş bitti, akıştasın ✨”. Seçtiğin aralıktan sık gelmez; 23:00–09:00 arası, tam ekran oyun/video, sunum ve Windows'ta rahatsız etme açıkken hiç gelmez.</small>
    </label>
    {#if f.nudges}
      <span class="seg" role="radiogroup" aria-label="Dürtme aralığı">
        {#each NUDGE_EVERY as [m, label] (m)}
          <button role="radio" aria-checked={f.nudgeEveryMin === m} class:on={f.nudgeEveryMin === m} onclick={() => set('nudgeEveryMin', m)}>{label}</button>
        {/each}
      </span>
    {/if}
    <input id="nudges" class="switch" type="checkbox" role="switch" checked={f.nudges} onchange={e => set('nudges', e.currentTarget.checked)} />
  </div>
  <div class="row">
    <span class="ic"><Icon name="drop" /></span>
    <label class="tx" for="water">
      <b>Su ve mola</b>
      <small>Hedefin su saatlerine eşit yayılır; Zody yalnız geride kalınca hatırlatır, hedef dolunca susar. Çentikteki bardağa ya da “İçtim”e dokununca sayılır. Sayaç yalnız bu bilgisayarda, şifreli durur. Tam ekran, sunum ve rahatsız etme açıkken gelmez.</small>
      {#if f.water}
        <span class="seg" role="radiogroup" aria-label="Günlük hedef">
          {#each WATER_GOALS as g (g)}
            <button role="radio" aria-checked={f.waterGoal === g} class:on={f.waterGoal === g} onclick={() => set('waterGoal', g)}>{g} bardak</button>
          {/each}
        </span>
        <span class="wh">
          Su saatleri
          <select aria-label="Su saatlerinin başı" value={f.waterFrom} onchange={e => set('waterFrom', Number(e.currentTarget.value))}>
            {#each hours(5, 14) as h (h)}<option value={h}>{clock(h)}</option>{/each}
          </select>
          –
          <select aria-label="Su saatlerinin sonu" value={f.waterTo} onchange={e => set('waterTo', Number(e.currentTarget.value))}>
            {#each hours(18, 24) as h (h)}<option value={h}>{clock(h)}</option>{/each}
          </select>
        </span>
      {/if}
    </label>
    {#if f.water}
      <span class="seg" role="radiogroup" aria-label="Su hatırlatması en sık" title="En sık bu aralıkla hatırlatır">
        {#each WATER_EVERY as [m, label] (m)}
          <button role="radio" aria-checked={f.waterEveryMin === m} class:on={f.waterEveryMin === m} onclick={() => set('waterEveryMin', m)}>{label}</button>
        {/each}
      </span>
    {/if}
    <input id="water" class="switch" type="checkbox" role="switch" checked={f.water} onchange={e => set('water', e.currentTarget.checked)} />
  </div>
  <label class="row">
    <span class="ic"><Icon name="spark" /></span>
    <span class="tx">
      <b>Sonuç bekler</b>
      <small>Dosya değiştiren bir tur bitince “Bitti” bildirimi kaybolmaz: çentikte “sonuç bekliyor” olarak kalır, üstüne gelince Uygula ya da Vazgeç. İkisi de yalnız bildirimi kapatır; Zodyvel dosyalara dokunmaz. Çentikte sırayla en çok 3 sonuç bekler, fazlası Gün sekmesinde liste olur.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.resultHold} onchange={e => set('resultHold', e.currentTarget.checked)} />
  </label>
  <div class="row">
    <span class="ic"><Icon name="clock" /></span>
    <label class="tx" for="wait-alert">
      <b>Bekleme hatırlatması</b>
      <small>Bir onay, soru ya da senden yanıt uzun süre beklerse çentikte bir kez hatırlatır ve ses çalar: “12 dk'dır onay bekliyor”.</small>
    </label>
    {#if f.waitAlert}
      <span class="seg" role="radiogroup" aria-label="Hatırlatma süresi">
        {#each MINUTES as m (m)}
          <button role="radio" aria-checked={f.waitAlertMin === m} class:on={f.waitAlertMin === m} onclick={() => set('waitAlertMin', m)}>{m} dk</button>
        {/each}
      </span>
    {/if}
    <input id="wait-alert" class="switch" type="checkbox" role="switch" checked={f.waitAlert} onchange={e => set('waitAlert', e.currentTarget.checked)} />
  </div>
</section>
{/if}

{#if show('claude')}
<section class="group">
  <h3>Uyanık tut</h3>
  <label class="row">
    <span class="ic"><Icon name="pc" /></span>
    <span class="tx">
      <b>AI çalışırken bilgisayar uyumasın</b>
      <small>AI bir işin ortasındayken bilgisayar kendiliğinden uyumaz; iş bitince ya da senden onay beklerken uyku serbest kalır. Prizdeyken ekran yine kendi süresinde kapanır. Kapağı kapatmak ve güç düğmesi her zaman uyutur.</small>
      {#if f.keepAwake && agentsOff}
        <span class="warn">AI ajanları modülü kapalı. <button class="link" onclick={() => go('moduller')}>Modüller</button></span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.keepAwake} onchange={e => set('keepAwake', e.currentTarget.checked)} />
  </label>
  {#if hasBattery}
    <label class="row" class:disabled={!f.keepAwake}>
      <span class="ic"><Icon name="battery" /></span>
      <span class="tx">
        <b>Pildeyken de</b>
        <small>Pil %20'ye inince ya da Windows pil tasarrufu açılınca kendiliğinden devreden çıkar. Yeni dizüstülerin çoğunda Windows pildeyken buna ancak ekran açıkken izin verir; orada iş bitene kadar ekran açık ve kilitsiz kalır.</small>
      </span>
      <input class="switch" type="checkbox" role="switch" checked={f.keepAwakeBattery} onchange={e => set('keepAwakeBattery', e.currentTarget.checked)} />
    </label>
  {/if}
</section>
<section class="group">
  <h3>Claude</h3>
  <label class="row">
    <span class="ic"><Icon name="plan" /></span>
    <span class="tx">
      <b>Plan onayı adada</b>
      <small>Claude plan modunda planını sunduğunda plan adada açılır; okuyup onaylarsın, reddedersin ya da ne değişmesi gerektiğini yazıp geri gönderirsin. Kapalıyken plan yalnız Claude penceresinde sorulur.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.planReview} onchange={e => set('planReview', e.currentTarget.checked)} />
  </label>
  <div class="row">
    <span class="ic"><Icon name="clock" /></span>
    <span class="tx">
      <b>Limit yenilenince devam</b>
      <small>Claude plan limitine takılırsa limit yenilenince ne olsun: Sor'da adada “Devam” düğmesi çıkar; Otomatik'te Claude kendiliğinden kaldığı yerden sürer (her yenilenmede bir kez, günde en çok 3; hemen yine takılırsa sorar). Yenilenme saati durum satırından okunur; haftalık limitte kendiliğinden devam edilmez.</small>
    </span>
    <span class="seg" role="radiogroup" aria-label="Limit yenilenince">
      {#each LIMIT_MODES as [value, label] (value)}
        <button role="radio" aria-checked={f.limitResume === value} class:on={f.limitResume === value} onclick={() => set('limitResume', value)}>{label}</button>
      {/each}
    </span>
  </div>
  <label class="row">
    <span class="ic"><Icon name="spark" /></span>
    <span class="tx">
      <b>Arama çubuğu</b>
      <small>{data.settings.shortcuts.search || 'Kısayol'} ile adada tek çubuk: hesap (15+3), Başlat menüsü uygulamaları, Zodyvel ayarları; hiçbirine uymazsa Enter tarayıcının kendi arama motoruyla arar. Tab ile Zody'ye sorarsın. Her şey yerel, sorgu kaydedilmez; Mağaza uygulamaları yok. Kısayol Kısayollar'dan değişir.</small>
      {#if f.quickSearch && !data.settings.shortcuts.search}
        <span class="warn">Kısayol atanmamış. <button class="link" onclick={() => go('kisayol')}>Kısayollar</button></span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.quickSearch} onchange={e => set('quickSearch', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="spark" /></span>
    <span class="tx">
      <b>Zody'ye sor</b>
      <small>{data.settings.shortcuts.ask || 'Kısayol'} ile adayı açmadan ekranın üstünde tek satırlık çubuk: hesap (12*7) orada yapılır; “10 dk sayaç”, “yapılacaklara süt al ekle” gibi işler AI'sız, diğer sorular Zody asistanına gider. Riskli işler yine onay ister. Yazdığın hiçbir yere kaydedilmez. Kapalıyken kısayol ve pencere yok.</small>
      {#if f.askBar && !data.settings.shortcuts.ask}
        <span class="warn">Kısayol atanmamış. <button class="link" onclick={() => go('kisayol')}>Kısayollar</button></span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.askBar} onchange={e => set('askBar', e.currentTarget.checked)} />
  </label>
  <details class="adv">
    <summary>Gelişmiş <span>7 ayar</span></summary>
  <label class="row">
    <span class="ic"><Icon name="ai" /></span>
    <span class="tx">
      <b>Ajana not</b>
      <small>AI ayrıntısından çalışan Claude oturumuna not bırakırsın: "Sonra" notu tur biterken yeni istek olarak gider, "Şimdi yönlendir" bir sonraki adımı durdurup notu iletir. Yalnız Claude Code'da, adadan onay modunda çalışır.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.agentNotes} onchange={e => set('agentNotes', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="ai" /></span>
    <span class="tx">
      <b>Yazma sahnesi</b>
      <small>Simge çubuğundaki ✎ ya da Ctrl+Alt+Y (Kısayollar'dan değişir) mini adada yazma sahnesini açar: açık bir oturuma not ya da yeni tur yazarsın. Ajana not artık buradan gider; ayrıntıda sıradaki notlar kalır.</small>
      {#if f.writeScene && classic}
        <span class="warn">Yalnız Yeni görünümde. <button class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.writeScene} onchange={e => set('writeScene', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="folder" /></span>
    <span class="tx">
      <b>Yeni görev ve devam</b>
      <small>Yazma sahnesinde "+ Yeni görev": klasör seçip görevi yazarsın, Claude Code arka planda başlar, adaya numaralı bir Zody olarak düşer. "Kapanmış ▾" son oturumları kaldığı yerden sürdürür. Planından gider.</small>
      {#if f.newTask && !f.writeScene}
        <span class="warn">Yazma sahnesi kapalı; görünmez.</span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.newTask} onchange={e => set('newTask', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="clock" /></span>
    <span class="tx">
      <b>Kartı sonraya katla</b>
      <small>Onay ve soru kartında "Sonra ⌄": kart cevaplanmadan küçülür, istek beklemeye devam eder; simge çubuğunda "1 onay bekliyor · göster" kalır.</small>
      {#if f.foldCard && classic}
        <span class="warn">Yalnız Yeni görünümde. <button class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.foldCard} onchange={e => set('foldCard', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="key" /></span>
    <span class="tx">
      <b>Onaya ve terminale git kısayolları</b>
      <small>Ctrl+Alt+O bekleyen onay ya da soru kartını adada açar; Ctrl+Alt+T onay bekleyen (yoksa seni bekleyen) oturumun penceresini öne getirir. İkisi de Kısayollar'dan değişir ya da kaldırılır.</small>
      {#if f.jumpKeys && classic}
        <span class="warn">Yalnız Yeni görünümde. <button class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.jumpKeys} onchange={e => set('jumpKeys', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="chart" /></span>
    <span class="tx">
      <b>Model ve bağlam doluluğu</b>
      <small>AI ayrıntısında oturumun modeli ve bağlamının ne kadar dolduğu. Claude'un oturum kaydının yalnız sonu, yalnız ayrıntı açıkken okunur.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.agentContext} onchange={e => set('agentContext', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="bell" /></span>
    <span class="tx">
      <b>Döngü uyarısı</b>
      <small>Ajan aynı komutu ya da aynı dosya düzenlemesini üst üste üç kez deneyip başaramazsa AI ayrıntısında sarı bir uyarı şeridi çıkar.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.loopAlert} onchange={e => set('loopAlert', e.currentTarget.checked)} />
  </label>
  </details>
  <div class="row">
    <span class="ic"><Icon name="chart" /></span>
    <label class="tx" for="plan-limit">
      <b>Claude limit kartları</b>
      <small>AI ayrıntısında iki hesap için iki kart: 5 saatlik ve haftalık limitten ne kadar hakkın kaldığı ve ne zaman yenilendiği; limit azalınca Zody’nin noktaları da söyler. Bilgiyi Claude Code'un durum satırına eklenen küçük bir köprü verir; kendi durum satırın varsa olduğu gibi çalışmaya devam eder. Yalnız Pro/Max aboneliğinde.</small>
      {#if f.planLimit && classic}
        <span class="warn">Yalnız Yeni görünümde. <button class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
      {/if}
    </label>
    <input id="plan-limit" class="switch" type="checkbox" role="switch" checked={f.planLimit} onchange={e => toggleLimit(e.currentTarget.checked)} />
  </div>
  {#if inTauri && status && (f.planLimit || status.installed || preview)}
    <div class="more">
      {#if status.error}
        <p class="err">{status.path}: {status.error}</p>
      {:else if f.planLimit && status.installed}
        <p class="sub">
          <span class="pill ok">Durum satırına bağlı</span>
          {#if status.original}Kendi durum satırın da çalışıyor: <code class="mono">{status.original}</code>{/if}
        </p>
      {:else if f.planLimit}
        <div class="line">
          <span class="warn">Claude Code'a bağlı değil; kartlar boş kalır.</span>
          <span class="sp"></span>
          {#if !preview}<button class="btn primary" disabled={busy || !status.hookReady} onclick={() => prepare('install')}>Bağla…</button>{/if}
        </div>
      {:else if status.installed}
        <div class="line">
          <span class="sub">Özellik kapalı ama durum satırı köprüsü hâlâ kurulu.</span>
          <span class="sp"></span>
          {#if !preview}<button class="btn" disabled={busy} onclick={() => prepare('remove')}>Durum satırını geri al…</button>{/if}
        </div>
      {/if}
      {#if preview}
        <div class="preview">
          <p class="ptitle">{preview.path} dosyasında şu değişiklikler yapılacak{previewDir ? " (2. hesap)" : ""}:</p>
          <ul>
            {#each preview.changes as change, i (i)}<li>{change}</li>{/each}
          </ul>
          <details>
            <summary>Dosyanın yeni hâlini göster</summary>
            <pre class="mono">{preview.content}</pre>
          </details>
          <div class="line">
            <span class="sp"></span>
            <button class="btn" disabled={busy} onclick={() => (preview = null)}>Vazgeç</button>
            <button class="btn primary" disabled={busy} onclick={apply}>Uygula</button>
          </div>
        </div>
      {/if}
      {#if limitError}<p class="err">{limitError}</p>{/if}
      {#if limitNotice}<p class="sub">{limitNotice}</p>{/if}
      {#if f.planLimit}
        <div class="accounts">
          <p class="sub">İki kart gösterilir: 5 saatlik ve haftalık kalan hak. 1. kart bu bilgisayardaki Claude Code klasörü; 2. kart aşağıdaki klasör (boşsa en son görülen diğer hesap). Sayı yalnız o hesapta Claude Code çalışınca güncellenir; masaüstü sohbetinin kullanımı için kartta “Kullanımı aç” var. Hesap adı, e-posta ya da şifre okunmaz.</p>
          <div class="line">
            <input class="text short" type="text" maxlength="24" placeholder="1. kart adı (ör. İş)" aria-label="1. kart adı" value={lp.first} onchange={e => setLimits('first', e.currentTarget.value)} />
            <input class="text short" type="text" maxlength="24" placeholder="2. kart adı (ör. Kişisel)" aria-label="2. kart adı" value={lp.second} onchange={e => setLimits('second', e.currentTarget.value)} />
          </div>
          <div class="line">
            <input class="text" type="text" maxlength="400" placeholder="2. hesabın Claude Code klasörü (ör. C:\Users\sen\.claude-kisisel)" aria-label="2. hesabın Claude Code klasörü" bind:value={dirDraft} onchange={saveDir} />
            {#if status2?.installed}<span class="pill ok">Bağlı</span>
            {:else if lp.secondDir && !preview}<button class="btn" disabled={busy || !status2 || !!status2.error || !status2.hookReady} onclick={() => prepare('install', lp.secondDir)}>Bağla…</button>{/if}
          </div>
          {#if status2?.error}<p class="err">{status2.error}</p>{/if}
          <p class="sub">2. hesabı CLI'da açmak için ayrı bir klasörle başlat: PowerShell'de <code class="mono">$env:CLAUDE_CONFIG_DIR="C:\Users\sen\.claude-kisisel"; claude</code>, ilk açılışta o hesapla giriş yap, sonra klasörü buraya yaz ve Bağla.</p>
        </div>
      {/if}
    </div>
  {/if}
  <label class="row">
    <span class="ic"><Icon name="chart" /></span>
    <span class="tx">
      <b>Kullanım ve maliyet özeti</b>
      <small>AI ayrıntısında bugünün ve bu haftanın token kullanımı ve tahmini API maliyeti; projeler, modeller ve geçen haftanın özeti. Claude'un bilgisayardaki kayıtlarından, yalnız AI paneli açıkken okunur; internete bir şey gönderilmez.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.usage} onchange={e => set('usage', e.currentTarget.checked)} />
  </label>
  <label class="row" class:disabled={!f.usage}>
    <span class="ic"><Icon name="today" /></span>
    <span class="tx">
      <b>Pazartesi haftalık özet</b>
      <small>Haftanın ilk açılışında çentikte bir kez geçen hafta: çalışma süresi, oturum ve dosya sayısı, en yoğun gün.</small>
      {#if !f.usage && f.weeklyRecap}<span class="warn">Kullanım özeti kapalı; haftalık özet de gösterilmez.</span>{/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.weeklyRecap} onchange={e => set('weeklyRecap', e.currentTarget.checked)} />
  </label>
</section>
{/if}

{#if show('diger')}
  <section class="group">
    <h3>Hava durumu</h3>
    <div class="row">
      <span class="ic"><Icon name="spark" /></span>
      <label class="tx" for="weather">
        <b>Hava durumu</b>
        <small>Ana ekrandaki hava kartı, masaüstü widget'ı ve Dock'un takvim paneli için. Open-Meteo'dan (anahtarsız) hava alınır. Konum izni istenmez; şehri sen yazarsın ve yalnız yuvarlanmış koordinatı gider. En çok 30 dakikada bir, yalnız kartlardan biri görünürken. Kapalıyken hiç istek yok.</small>
        {#if f.widgetWeather}
          <span class="seg city">
            <input class="text short" type="text" maxlength="60" placeholder="Şehir (ör. Ankara)" aria-label="Hava durumu şehri" bind:value={cityDraft} onkeydown={e => e.key === 'Enter' && saveCity()} />
            <button class="btn" disabled={cityBusy || !cityDraft.trim()} onclick={saveCity}>{cityBusy ? 'Aranıyor…' : 'Kaydet'}</button>
          </span>
          {#if cityMsg}<span class={cityMsg.ok ? 'sub' : 'err'}>{cityMsg.text}</span>
          {:else if !f.weatherCity}<span class="warn">Şehir seçilmedi; seçene kadar hava görünmez ve istek atılmaz.</span>{/if}
        {/if}
      </label>
      <input id="weather" class="switch" type="checkbox" role="switch" checked={f.widgetWeather} onchange={e => set('widgetWeather', e.currentTarget.checked)} />
    </div>
  </section>
{#if hasBattery}
  <section class="group">
    <h3>Pil</h3>
    <label class="row">
      <span class="ic"><Icon name="battery" /></span>
      <span class="tx">
        <b>Bilgisayar ekranında pil</b>
        <small>Bilgisayar bölümünde dördüncü gösterge: pil yüzdesi, şarj durumu ve Windows'un tahmini kalan süresi.</small>
        {#if pcOff && f.battery}
          <span class="warn">Bilgisayar modülü kapalı. <button class="link" onclick={() => go('moduller')}>Modüller</button></span>
        {/if}
      </span>
      <input class="switch" type="checkbox" role="switch" checked={f.battery} onchange={e => set('battery', e.currentTarget.checked)} />
    </label>
    <label class="row">
      <span class="ic"><Icon name="bell" /></span>
      <span class="tx">
        <b>Pil bildirimleri</b>
        <small>Şarja takınca ya da çıkarınca, pil %20 ve %10'a inince çentikte kısa not. Windows değişikliği bildirir; sürekli ölçüm yapılmaz.</small>
      </span>
      <input class="switch" type="checkbox" role="switch" checked={f.batteryAlerts} onchange={e => set('batteryAlerts', e.currentTarget.checked)} />
    </label>
    <label class="row">
      <span class="ic"><Icon name="battery" /></span>
      <span class="tx">
        <b>Şarj anı</b>
        <small>Kablo takılınca çentik 2 saniye yeşil yıldırım, pil yüzdesi ve saat gösterir; çıkarınca daha sade hâli, %100'e varınca bir kez "Doldu". Ada kapalıyken çıkar. Kapalıyken hiçbir şey dinlenmez.</small>
      </span>
      <input class="switch" type="checkbox" role="switch" checked={f.chargeMoment} onchange={e => set('chargeMoment', e.currentTarget.checked)} />
    </label>
  </section>
{/if}

<section class="group">
  <h3>Müzik ve Bugün</h3>
  <label class="row">
    <span class="ic"><Icon name="music" /></span>
    <span class="tx">
      <b>Kapaktan renk</b>
      <small>Müzik kartı ve oynat düğmesi çalan parçanın kapak rengini alır. Renk kapak değişince bir kez bulunur; sürekli iş yapılmaz.</small>
      {#if f.coverTint && classic}
        <span class="warn">Yalnız Yeni görünümde. <button class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
      {:else if f.coverTint && musicOff}
        <span class="warn">Müzik modülü kapalı. <button class="link" onclick={() => go('moduller')}>Modüller</button></span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.coverTint} onchange={e => set('coverTint', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="clock" /></span>
    <span class="tx">
      <b>Odak modu</b>
      <small>Modlarda “25/5 odak döngüsü” seçeneği: 25 dk odak, 5 dk mola; dört odaktan sonra 15 dk uzun mola, mod sürdükçe baştan. Her geçişte çentikte kısa not ve zil.</small>
      {#if f.focus && modesOff}
        <span class="warn">Modlar modülü kapalı. <button class="link" onclick={() => go('moduller')}>Modüller</button></span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.focus} onchange={e => set('focus', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="today" /></span>
    <span class="tx">
      <b>Sabah notu</b>
      <small>06:00–11:00 arasında Gün sekmesinin üstünde tek kart: bugünkü ilk iş, açık görevler, okunmamış posta, dizüstüyse pil ve dün biten AI görevleri. Yapay zekâ yok, hazır şablondan yazılır; verisi olmayan satır çıkmaz. O gün kapatınca geri gelmez.</small>
      {#if f.morningNote && todayOff}
        <span class="warn">Bugün modülü kapalı. <button class="link" onclick={() => go('moduller')}>Modüller</button></span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.morningNote} onchange={e => set('morningNote', e.currentTarget.checked)} />
  </label>
</section>

<section class="group">
  <h3>Site izleme</h3>
  <label class="row">
    <span class="ic"><Icon name="pc" /></span>
    <span class="tx">
      <b>Site izle</b>
      <small>En çok 5 adrese 5 dakikada bir hafif istek (yalnız başlık, sayfa okunmaz; yapay zekâ yok). Site yanıt vermezse renk alanı kısa bir süre kırmızıya döner ve çentikte “yanıt vermiyor” notu çıkar; site yeniden açılıp tekrar düşmedikçe ikinci uyarı yok. Kapalıyken hiçbir istek gitmez.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.siteWatch} onchange={e => set('siteWatch', e.currentTarget.checked)} />
  </label>
  {#if f.siteWatch}<SiteWatch />{/if}
</section>

<section class="group">
  <h3>Dosyalar</h3>
  <label class="row">
    <span class="ic"><Icon name="folder" /></span>
    <span class="tx">
      <b>Dosya rafı</b>
      <small>Bir dosyayı ekranın üstündeki adaya sürükle, rafta dursun; sonra raftan tutup başka bir uygulamaya bırak. Dosyalar kopyalanmaz ya da taşınmaz, raf yalnız yerlerini hatırlar. Sürükleme yokken hiçbir iş yapılmaz.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.shelf} onchange={e => set('shelf', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="ai" /></span>
    <span class="tx">
      <b>Raftan Claude'a sor</b>
      <small>Raftaki bir dosyanın üstüne gelince "Sor": yazma sahnesi o dosya ekli açılır, sorunu açık bir oturuma ya da yeni göreve gönderirsin. Dosyanın kendisi gönderilmez, Claude yolunu alıp kendisi okur.</small>
      {#if f.shelfAsk && classic}
        <span class="warn">Yalnız Yeni görünümde. <button class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
      {:else if f.shelfAsk && (!f.shelf || !f.writeScene)}
        <span class="warn">Dosya rafı ve Yazma sahnesi açık olmalı.</span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.shelfAsk} onchange={e => set('shelfAsk', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="ai" /></span>
    <span class="tx">
      <b>Dosyayı çentiğe bırak</b>
      <small>Dosyayı adaya sürükleyip açık bir oturumun adına bırakınca yazma sahnesi o oturum seçili açılır ve dosyanın yalnız yolu eklenir. İçeriği okunmaz, panoya kopyalanmaz, Enter'a basılmaz; gönderen sensin.</small>
      {#if f.fileDrop && (!f.shelf || !f.writeScene)}
        <span class="warn">Dosya rafı ve Yazma sahnesi açık olmalı.</span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.fileDrop} onchange={e => set('fileDrop', e.currentTarget.checked)} />
  </label>
</section>

<section class="group">
  <h3>Kaynaklar</h3>
  <label class="row">
    <span class="ic"><Icon name="grid" /></span>
    <span class="tx">
      <b>Kaynaklar düzeni</b>
      <small>AI sekmesi “Kaynaklar” olur: Mail ve GitHub gibi AI dışı kaynaklar adada, o an en önemlisi solda. Hangi kaynakların açık olduğu ve bağlantıları Kaynaklar sayfasında.</small>
      {#if f.sources && classic}
        <span class="warn">Yalnız Yeni görünümde. <button class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
      {:else}
        <span class="warn"><button class="link" onclick={() => go('kaynaklar')}>Kaynaklar sayfası</button></span>
      {/if}
    </span>
    <input class="switch" type="checkbox" role="switch" checked={f.sources} onchange={e => set('sources', e.currentTarget.checked)} />
  </label>
  <label class="row">
    <span class="ic"><Icon name="link" /></span>
    <span class="tx">
      <b>Bilgisayarımdaki depolar (yerel commit)</b>
      <small>GitHub kutucuğunda “Depolarım”: bilgisayardaki depolarda commitlenmemiş değişiklikler, onaylı Commit ve Push. Yalnız istenince bakar (Depolarım açılınca, Yenile’de); arka planda çalışmaz. Klasörler Kaynaklar › GitHub’da.</small>
      <span class="warn"><button class="link" onclick={() => go('kaynaklar')}>Kaynaklar sayfası</button></span>
    </span>
    <input
      class="switch"
      type="checkbox"
      role="switch"
      checked={f.localGit}
      onchange={e => {
        const on = e.currentTarget.checked;
        void update(s => {
          s.features.localGit = on;
          if (on) s.features.sources = s.features.sourceGithub = true;
        });
      }}
    />
  </label>
</section>

<div class="foot">
  <button class="btn" disabled={!changed} onclick={() => update(s => (s.features = defaultFeatures()))}>Varsayılana dön</button>
</div>
{/if}

<style>
  .wh {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 8px;
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  .wh select {
    height: 28px;
    padding: 0 8px;
    border: 0;
    border-radius: 9px;
    font: inherit;
    color: var(--text);
    color-scheme: dark;
    background: var(--surface-2);
  }
  .tx .warn {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  label.tx {
    cursor: pointer;
  }
  .row.disabled .tx b {
    color: var(--text-2);
  }
  .foot {
    display: flex;
    justify-content: flex-end;
  }
  .more {
    display: grid;
    gap: 8px;
    padding: 0 16px 14px 64px;
  }
  .more p {
    margin: 0;
  }
  .sub {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  .sub code {
    word-break: break-all;
    font-size: var(--fs-11);
  }
  .accounts {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 6px;
  }
  input.text {
    flex: 1;
    min-width: 220px;
    height: 30px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    color: var(--text);
    padding: 0 10px;
    font: inherit;
    font-size: 12.5px;
  }
  input.text.short {
    flex: 0 1 200px;
    min-width: 140px;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .sp {
    flex: 1;
  }
  .preview {
    display: grid;
    gap: 6px;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--surface-2);
  }
  .ptitle {
    font-weight: 600;
    font-size: var(--fs-12-5);
    word-break: break-all;
  }
  ul {
    margin: 0;
    padding-left: 18px;
    font-size: var(--fs-12);
    color: var(--text-2);
    display: grid;
    gap: 3px;
  }
  details {
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  pre {
    max-height: 220px;
    overflow: auto;
    margin: 6px 0 0;
    padding: 8px;
    border-radius: 8px;
    background: var(--island);
    font-size: var(--fs-11);
    color: var(--text);
    user-select: text;
  }
</style>
