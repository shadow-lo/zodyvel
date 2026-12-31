<script lang="ts">
  // Görünüm (K1, design/tema-kokpit.html): üstte üç tema kartı (tema = düzen: Zody, Saat, Kokpit), seçili temanın
  // altında renk tonu (vurgu + ada rengi), sonra animasyon ve sekme çubuğundaki uygulama kısayolları. Seçim hemen
  // adaya da uygulanır. Veri alanları aynı: appearance.layout, appearance.theme, appearance.surface. Rengi kendinden olan
  // temada (Piksel) vurgu, ada rengi ve zemin satırları yerine o temanın renkleri çıkar (appearance.pixelTone).
  import { data } from '../../lib/store.svelte';
  import { READY } from '../../lib/i18n';
  import { addApp, appHue, appIcon, appLetter, isWebApp, moveApp, pickApp, removeApp } from '../../lib/apps.svelte';
  import { MAX_APPS } from '../../lib/types';
  import { pixelToneById } from '../../lib/pixel';
  import { LAYOUTS, SURFACES, THEMES, layoutById, surfaceById, themeById, themeOf } from '../../lib/theme';
  import Character from '../../mascot/Character.svelte';
  import { CHARACTERS, type CharacterId } from '../../mascot/characters';
  import Icon from '../Icon.svelte';
  import { update } from '../state.svelte';
  import { motionLevel, osReducedMotion, setMotion } from '../../lib/motion';
  import type { MotionLevel } from '../../lib/types';

  const MOTIONS: [MotionLevel, string][] = [['full', 'Tam'], ['less', 'Az'], ['off', 'Kapalı']];
  const osReduce = osReducedMotion();
  const motion = $derived(motionLevel(data.settings.island));

  const current = $derived(data.settings.appearance);
  const island = $derived(surfaceById(current.surface).island);
  const accent = $derived(themeById(current.theme));
  const layout = $derived(layoutById(current.layout));
  const def = $derived(themeOf(current.layout));
  /** Seçili Piksel rengi: kartın küçük resmi ve "Renk" satırı. */
  const pixel = $derived(pixelToneById(current.pixelTone));
  const apps = $derived(data.settings.apps ?? []);

  const crew = Object.entries(CHARACTERS) as [CharacterId, (typeof CHARACTERS)[CharacterId]][];

  // Site ya da elle yol ekleme. Uygulama seçici adadaki "+" ile aynı.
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

<header class="page-head">
  <h1>Görünüm</h1>
  <p>Tema adanın düzenini (ana ekran, sayfalar), renk tonu rengini değiştirir. Durum renkleri (onay turuncu, bitti yeşil, hata kırmızı) her renkte aynı kalır.</p>
</header>

<section class="group">
  <h3>Dil</h3>
  <label class="row">
    <span class="tx"><b>Arayüz dili</b><small>Bütün pencereler hemen yenilenir. AI'ların yazdıkları ve proje adların olduğu gibi kalır</small></span>
    <select aria-label="Arayüz dili" value={data.settings.language ?? 'tr'} onchange={e => update(n => (n.language = e.currentTarget.value))}>
      <option value="auto">Windows ile aynı</option>
      {#each READY as l (l.id)}<option value={l.id} lang={l.id}>{l.name}</option>{/each}
    </select>
  </label>
</section>

<section class="group">
  <h3>Tema</h3>
  <div class="layouts" role="radiogroup" aria-label="Tema" style:--a={accent.accent} style:--a2={accent.accent2} style:--isl={island}>
    {#each LAYOUTS as l (l.id)}
      <button class="layout" class:on={layout.id === l.id} role="radio" aria-checked={layout.id === l.id} onclick={() => update(n => (n.appearance.layout = l.id))}>
        <span class="pv {l.id}" class:flat={themeOf(l.id).groups === 'flat'} style:--pa={pixel.accent} style:--psky={pixel.sky[1]} style:--pdot="rgb({pixel.dot} / 0.16)" style:--pglow="rgb({pixel.glow} / 0.5)" aria-hidden="true">
          <span class="isl">
            {#if l.id === 'zody'}
              <i class="eye"></i><i class="card"></i>
            {:else if l.id === 'clock'}
              <i class="big"></i><i class="c1"></i><i class="c2"></i>
            {:else if l.id === 'sade'}
              <i class="t0"></i><i class="t1"></i><i class="t2"></i><i class="t3"></i><i class="t4"></i><i class="l1"></i><i class="l2"></i>
            {:else if l.id === 'tabs' || l.id === 'pixel'}
              <i class="t0"></i><i class="t1"></i><i class="t2"></i><i class="t3"></i><i class="t4"></i><i class="t5"></i><i class="pa"></i><i class="pb"></i>
            {:else}
              <i class="tabs"></i><i class="s1"></i><i class="s2"></i><i class="s3"></i><i class="det"></i>
            {/if}
          </span>
        </span>
        <span class="name"><b>{l.name}{#if l.fresh}<em class="new">YENİ</em>{/if}</b><small>{l.note}</small></span>
      </button>
    {/each}
  </div>
  {#if current.layout === 'cockpit'}
    <div class="row">
      <span class="tx"><b>Adın</b><small>Kokpit selamında: "İyi akşamlar, {current.name.trim() || 'adın'}". Boş bırakabilirsin.</small></span>
      <input class="name-in" type="text" maxlength="24" placeholder="Ad" aria-label="Selamdaki adın" value={current.name} onchange={e => update(n => (n.appearance.name = e.currentTarget.value.trim()))} />
    </div>
    <label class="row">
      <span class="tx"><b>Dünden kalanı hatırla</b><small>Boş Kokpit'te en son biten iş görünür. Yalnız oturumun adı, klasörü, son sözün başı ve zamanı bu bilgisayarda saklanır (7 gün, en çok 20 kayıt); komut ve dosya içeriği hiç. Kapatınca kayıt silinir.</small></span>
      <input class="switch" type="checkbox" role="switch" checked={data.settings.features.recall} onchange={e => update(n => (n.features.recall = e.currentTarget.checked))} />
    </label>
  {/if}
  {#if def.groups === 'flat' && !def.compact}
    <!-- Sekmeler düzenine (Sekmeler, Piksel) özel: ilk sekmenin açılış ekranı; Sade'de ana ekran yok. Diğer temaların kendi ana ekranı var (Zody'de karşılama zaten
         mini sahne, Saat'te saat, Kokpit'te Kokpit); orada bu seçenek yok. -->
    <div class="row">
      <span class="tx"><b>Açılış ekranı</b><small>İlk sekmede ne açılsın · AI Yöneticisi: oturumlar ve ayrıntı · Karşılama Ekranı: müzik, takvim, hava, su gibi seçtiğin parçalar</small></span>
      <span class="seg">
        <button class:on={current.tabsHome !== 'welcome'} onclick={() => update(n => (n.appearance.tabsHome = 'ai'))}>AI Yöneticisi</button>
        <button class:on={current.tabsHome === 'welcome'} onclick={() => update(n => (n.appearance.tabsHome = 'welcome'))}>Karşılama Ekranı</button>
      </span>
    </div>
  {/if}
  <div class="tone">
    <div class="tone-h">{layout.name} için renk tonu</div>
    {#if def.tone}
    <div class="row">
      <span class="tx"><b>Renk</b><small>Zemin, ışık ve simgeler birlikte değişir · Vurgu ve ada rengi seçimin diğer temalar için saklanır</small></span>
      <span class="seg" role="radiogroup" aria-label="Piksel rengi">
        {#each def.tone as t (t.id)}
          <button class="px-tone" class:on={pixel.id === t.id} role="radio" aria-checked={pixel.id === t.id} title={t.note} style:--c={t.accent} onclick={() => update(n => (n.appearance.pixelTone = t.id))}><i aria-hidden="true"></i>{t.name}</button>
        {/each}
      </span>
    </div>
    {:else}
    <div class="row">
      <span class="tx"><b>Vurgu</b><small>Anahtarlar, seçili sayfa, Zody'nin çerçevesi</small></span>
      <span class="sws" role="radiogroup" aria-label="Vurgu rengi">
        {#each THEMES as t (t.id)}
          <button class:on={current.theme === t.id} role="radio" aria-checked={current.theme === t.id} aria-label={t.name} title="{t.name} · {t.note}" style:--c={t.accent} onclick={() => update(n => (n.appearance.theme = t.id))}></button>
        {/each}
      </span>
      <span class="sw-name">{accent.name}</span>
    </div>
    <div class="row">
      <span class="tx"><b>Ada rengi</b><small>Çentiğin ve kartların zemini</small></span>
      <span class="seg">
        {#each SURFACES as sf (sf.id)}
          <button class:on={current.surface === sf.id} onclick={() => update(n => (n.appearance.surface = sf.id))}>{sf.name}</button>
        {/each}
      </span>
    </div>
    {#if def.glass}
      <div class="row">
        <span class="tx"><b>Ada zemini</b><small>Cam: açık panelin arkası buzlu görünür, arkada bir uygulama varken ton ona uyar · Düz: tek renk</small></span>
        <span class="seg">
          <button class:on={current.glass !== false} onclick={() => update(n => (n.appearance.glass = true))}>Cam</button>
          <button class:on={current.glass === false} onclick={() => update(n => (n.appearance.glass = false))}>Düz</button>
        </span>
      </div>
    {/if}
    {/if}
  </div>
</section>

<section class="group">
  <h3>Karakterler</h3>
  <label class="row">
    <span class="tx"><b>Tatlı Zody'ler</b><small>Her AI ve servis kendi karakteriyle görünür. Kapalıyken hepsi bildiğin Zody. Piksel temasında Zody piksel kalır</small></span>
    <input class="switch" type="checkbox" role="switch" checked={!!current.cuteZody} onchange={e => update(n => (n.appearance.cuteZody = e.currentTarget.checked))} />
  </label>
  <!-- Kimin kim olduğu: durağan çizim, hareket yok. -->
  <div class="crew" class:off={!current.cuteZody}>
    {#each crew as [id, c] (id)}<span><Character {id} size={44} /><small>{c.name}</small></span>{/each}
  </div>
</section>

<section class="group">
  <h3>Hareket</h3>
  <div class="row">
    <span class="ic"><Icon name="motion" /></span>
    <span class="tx"><b>Animasyon</b><small>Tam: yaylı açılış, kademeli belirme · Az: kısa geçişler · Kapalı: hareket yok, plak durur{osReduce && motion === 'full' ? ' · Windows animasyonları kapalı: Az uygulanıyor' : ''}</small></span>
    <span class="seg">
      {#each MOTIONS as [id, label] (id)}
        <button class:on={motion === id} onclick={() => update(s => setMotion(s.island, id))}>{label}</button>
      {/each}
    </span>
  </div>
</section>

<section class="group">
  <h3>Uygulama kısayolları</h3>
  <p class="note">Sekme çubuğunun sağında en çok {MAX_APPS} uygulama ya da site. Adadaki "+" uygulama seçer; site buradan eklenir.</p>
  {#each apps as app, i (app.id)}
    {@const icon = appIcon(app)}
    <div class="row">
      <span class="app" style:--hue={appHue(app)} class:img={!!icon}>
        {#if icon}<img src={icon} alt="" />{:else if isWebApp(app)}🌐{:else}{appLetter(app)}{/if}
      </span>
      <span class="tx"><b>{app.name}</b><small class="target">{app.target}</small></span>
      <button class="btn" disabled={i === 0} aria-label="Yukarı taşı" onclick={() => moveApp(app.id, -1)}>↑</button>
      <button class="btn" disabled={i === apps.length - 1} aria-label="Aşağı taşı" onclick={() => moveApp(app.id, 1)}>↓</button>
      <button class="btn" onclick={() => removeApp(app.id)}>Kaldır</button>
    </div>
  {/each}
  {#if apps.length < MAX_APPS}
    <form class="row add" onsubmit={addUrl}>
      <input type="text" placeholder="Site adresi (ör. mail.google.com)" bind:value={url} aria-label="Site adresi" />
      <input type="text" class="short" placeholder="Ad (isteğe bağlı)" bind:value={label} aria-label="Kısayol adı" />
      <button class="btn primary" type="submit" disabled={!url.trim()}>Ekle</button>
      <button class="btn" type="button" onclick={pick}>Uygulama seç…</button>
    </form>
  {/if}
  {#if appError}<p class="note err" role="status">{appError}</p>{/if}
</section>

<style>
  select {
    flex: none;
    max-width: 200px;
    padding: 7px 10px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-12);
  }
  .note {
    margin: 0;
    padding: 0 16px 10px;
    color: var(--text-3);
    font-size: var(--fs-11);
  }
  .note.err {
    color: var(--red);
    padding-top: 8px;
  }
  .crew {
    display: grid;
    grid-template-columns: repeat(8, 1fr);
    gap: 6px;
    padding: 8px 16px 14px;
  }
  .crew.off {
    opacity: 0.45;
  }
  .crew span {
    display: grid;
    justify-items: center;
    gap: 5px;
    min-width: 0;
  }
  .crew small {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-3);
    font-size: var(--fs-11);
  }
  .app {
    width: 30px;
    height: 30px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 9px;
    color: #fff;
    font-weight: 650;
    background: hsl(var(--hue) 55% 42%);
  }
  .app.img {
    background: var(--surface-2);
  }
  .app img {
    width: 22px;
    height: 22px;
  }
  .target {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 360px;
  }
  .add input {
    flex: 1;
    min-width: 0;
    padding: 7px 10px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
  }
  .add input.short {
    flex: 0 0 150px;
  }
  /* Tema kartı: düzenin küçük resmi (masaüstünün üstünden sarkan ada). Renkler seçili renk tonundan (--a vurgu,
     --isl ada zemini); durum renkleri sabit. Yalnız seçimde transform/renk geçişi, boşta hareket yok. */
  .layouts {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 10px;
    padding: 12px 16px 14px;
  }
  .layout {
    border-radius: 12px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    padding: 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    text-align: left;
    transition:
      border-color 140ms,
      transform 140ms var(--spring);
  }
  .layout:hover {
    border-color: var(--line-strong);
    transform: translateY(-1px);
  }
  .layout.on {
    border-color: var(--a);
    box-shadow: inset 0 0 0 1px var(--a);
  }
  .pv {
    height: 78px;
    border-radius: 9px;
    background: color-mix(in srgb, var(--a) 9%, #1c1e27);
    box-shadow: inset 0 0 0 1px var(--wa-5);
    display: flex;
    justify-content: center;
    overflow: hidden;
  }
  .isl {
    position: relative;
    width: 82%;
    height: 66px;
    border-radius: 0 0 13px 13px;
    background: var(--isl);
    box-shadow: 0 6px 14px var(--ka-35);
  }
  .isl i {
    position: absolute;
    display: block;
    border-radius: 4px;
    background: var(--wa-10);
  }
  /* Zody: küçük hap ve altında mini AI kartı. */
  .zody .eye {
    left: 42%;
    top: 5px;
    width: 16%;
    height: 9px;
    border-radius: 5px;
    box-shadow: inset 0 0 0 1.5px var(--a);
    background: transparent;
  }
  .zody .card {
    left: 10%;
    top: 20px;
    width: 80%;
    height: 36px;
    border-radius: 7px;
    background: #14161d;
    border-left: 3px solid var(--a);
  }
  /* Sekmeler (T2): üstte tek sıra küçük kare simgeler (ilki vurgulu), altında iki panel. */
  .pv.flat .t0,
  .pv.flat .t1,
  .pv.flat .t2,
  .pv.flat .t3,
  .pv.flat .t4,
  .pv.flat .t5 {
    top: 5px;
    width: 7%;
    height: 8px;
    border-radius: 2.5px;
  }
  .pv.flat .t0 {
    left: 26%;
    background: transparent;
    box-shadow: inset 0 0 0 1.5px var(--a);
  }
  .pv.flat .t1 { left: 34.5%; }
  .pv.flat .t2 { left: 43%; }
  .pv.flat .t3 { left: 51.5%; }
  .pv.flat .t4 { left: 60%; }
  .pv.flat .t5 { left: 68.5%; }
  .pv.flat .pa,
  .pv.flat .pb {
    top: 20px;
    height: 36px;
    border-radius: 6px;
    background: #14161d;
  }
  .pv.flat .pa {
    left: 8%;
    width: 48%;
  }
  .pv.flat .pb {
    left: 60%;
    width: 32%;
  }
  /* Piksel: aynı düzen, küçük kareli koyu zeminde; seçili sekme ışıklı. */
  .pv.pixel .isl {
    background:
      conic-gradient(from 270deg at 2px 2px, var(--pdot) 90deg, transparent 0) 0 0 / 5px 5px,
      var(--psky);
  }
  .pv.pixel .isl i {
    border-radius: 1.5px;
  }
  .pv.pixel .t0 {
    background: color-mix(in srgb, var(--pa) 45%, transparent);
    box-shadow:
      inset 0 0 0 1px var(--pa),
      0 0 7px var(--pglow);
  }
  .pv.pixel .pa,
  .pv.pixel .pb {
    background: color-mix(in srgb, var(--pa) 10%, var(--psky));
  }
  /* Sade: aynı çubuk, küçük ada, kart yerine iki satır. */
  .pv.sade .isl {
    width: 58%;
    height: 42px;
  }
  .pv.sade .l1,
  .pv.sade .l2 {
    left: 12%;
    top: 20px;
    width: 76%;
    height: 5px;
    border-radius: 2.5px;
  }
  .pv.sade .l2 {
    top: 29px;
    width: 52%;
  }
  .px-tone {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .px-tone i {
    width: 8px;
    height: 8px;
    border-radius: 1.5px;
    background: var(--c);
  }
  /* Saat: solda büyük saat, sağda iki kart. */
  .clock .big {
    left: 8%;
    top: 10px;
    width: 38%;
    height: 46px;
    background: color-mix(in srgb, var(--a) 22%, #24262f);
  }
  .clock .c1,
  .clock .c2 {
    left: 52%;
    width: 40%;
    height: 20px;
  }
  .clock .c1 {
    top: 10px;
  }
  .clock .c2 {
    top: 36px;
  }
  /* Kokpit: üstte sayfa satırı, solda oturumlar (durum renkleriyle), sağda seçili oturum. */
  .cockpit .tabs {
    left: 6%;
    top: 5px;
    width: 88%;
    height: 6px;
    background: var(--wa-14);
  }
  .cockpit .s1,
  .cockpit .s2,
  .cockpit .s3 {
    left: 6%;
    width: 30%;
    height: 10px;
  }
  .cockpit .s1 {
    top: 17px;
    background: color-mix(in srgb, var(--st-approval) 70%, transparent);
  }
  .cockpit .s2 {
    top: 31px;
    background: color-mix(in srgb, var(--a) 70%, transparent);
  }
  .cockpit .s3 {
    top: 45px;
  }
  .cockpit .det {
    left: 40%;
    top: 17px;
    width: 54%;
    height: 38px;
    background: #14161d;
  }
  .name b {
    display: block;
    font-size: var(--fs-12-5);
  }
  .name small {
    color: var(--text-3);
    font-size: var(--fs-11);
  }
  .new {
    font-style: normal;
    font-size: 9.5px;
    font-weight: 650;
    color: var(--on-accent);
    background: var(--accent);
    padding: 2px 5px;
    border-radius: 5px;
    margin-left: 6px;
    vertical-align: 1px;
  }
  /* Renk tonu: seçili temanın altında; vurgu yuvarlakları ve ada rengi. */
  .name-in {
    width: 180px;
    flex: none;
  }
  .tone {
    margin: 0 16px 16px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: var(--surface-2);
  }
  .tone-h {
    padding: 10px 16px 2px;
    color: var(--text-3);
    font-size: var(--fs-11);
  }
  .sws {
    display: inline-flex;
    gap: 8px;
    flex: none;
  }
  .sws button {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--c);
    box-shadow: inset 0 0 0 1px var(--wa-15);
    transition: transform 140ms var(--spring);
  }
  .sws button:hover {
    transform: scale(1.08);
  }
  .sws button.on {
    box-shadow:
      0 0 0 2px var(--surface-2),
      0 0 0 3.5px var(--text);
  }
  .sw-name {
    width: 70px;
    flex: none;
    color: var(--text-3);
    font-size: var(--fs-11);
  }
</style>
