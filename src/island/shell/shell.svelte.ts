// Ada kabuğu (DERIN 4.4): seviye geçişleri (durum makinesi), ortak türetilmiş durum ve parçaların bağlanması.
// Parçalar (çentik, bildirim, imleç, yönlendirici, ısıtma) bu nesneyi paylaşır; Island.svelte yalnız çizer.
import { flushSync, untrack } from 'svelte';
import { initial, step, type IslandInput, type IslandState, type Tab } from '../../lib/island-machine';
import { inTauri, on, call } from '../../lib/ipc';
import { away, trackDone } from '../../lib/cockpit.svelte';
import { clearRecall, recallOn, rememberDone } from '../../lib/recall.svelte';
import { sessionDots } from '../../lib/cockpit';
import { pinsOn, todoListOn, type VolumeOsd } from '../../lib/types';
import * as store from '../../lib/store.svelte';
import { context, data, loadSettings, noteActivity, setSystemWatch } from '../../lib/store.svelte';
import { pixelToneById } from '../../lib/pixel';
import { applyTheme, themeOf } from '../../lib/theme';
import { brightShot, compactBar, compactTab, firstIsHome, fitsSmall, glowOf, type Glow } from '../../lib/sade';
import { applyCoverTone } from '../../lib/cover';
import { eqLive, motionLevel, osReducedMotion } from '../../lib/motion';
import { openTab as pickOpenTab, saveTab, savedTab } from '../../lib/recent';
import { Greeter } from '../greeter.svelte';
import { helloInfo, SETUP_ROWS, setupDot, setupState } from '../../lib/peek';
import { hm, isoDay, nextPlan } from '../../lib/agenda';
import { COMPACT_VIEWS, type ViewKey } from '../tab-views';
import { COMPACT, HIDDEN, MINI, sizeFor, type Size } from '../levels';
import type { FieldState } from '../parts/ColorField.svelte';
import { dockItems, pickScene, sceneField, type SceneInput } from '../../lib/scene';
import { glanceHeight, glanceLines, JOBS_STRIP_H, menuOn, MUSIC_STRIP_H, musicStripOn, rowsMode, type GlanceLine, type JobChip } from '../../lib/glance';
import { HOME_SIZE } from '../../lib/home';
import { remote, watchRemote } from '../../lib/remote.svelte';
import { hub, hubOn, mailOpened, sourceState, watchSources } from '../../lib/sources.svelte';
import { askMerge, chat, offerTodo, watchChat, watchFound, watchSaved } from '../../lib/chat.svelte';
import { watchWinNotes } from '../../lib/win-notes.svelte';
import { showCalls, showRinging, watchCalls } from '../../lib/calls.svelte';
import { privacyTone, showPrivacy, watchPrivacy } from '../../lib/privacy.svelte';
import { openDefter, type JobsChanged, type MergeAsk, type WatchFound } from '../../lib/jobs';
import { NotchState } from './notch.svelte';
import { CallsState } from './calls.svelte';
import { Notices } from './notice.svelte';
import { Stage } from './stage.svelte';
import { Cursor } from './cursor.svelte';
import { Router } from './router.svelte';
import { Warmup } from './warm.svelte';
import { IslandGlass } from './glass.svelte';
import { WinterShow } from './winter.svelte';
import { linkDock } from './dock-link.svelte';
import { stripBox, type Shown } from '../../profiles/model';

export class IslandShell {
  island = $state<IslandState>({ ...initial, tab: savedTab() ?? initial.tab });
  ctx = $derived(context());
  // Açılışta gelecek bölüm (recent.ts openTab): bekleyen onay › "Son bıraktığım" (Ayarlar › Ada) ›
  // "En son hareketli bölümde aç" (Özellikler → Ada) › her zamanki kural (ctx.hoverTab).
  openTab = $derived<Tab>(
    pickOpenTab({
      on: data.settings.features.recentTab,
      last: data.settings.island.hover === 'last' ? this.island.tab : null,
      ctx: this.ctx,
      activity: data.activity,
      sourcesAt: hubOn() ? hub.urgentAt : 0,
    }),
  );
  // Kapatılan bir modülün bölümü açık kaldıysa ilk görünen bölüme geçilir.
  tab = $derived<Tab>(this.ctx.tabs.includes(this.island.tab) ? this.island.tab : (this.ctx.tabs[0] ?? 'ai'));
  features = $derived(data.settings.features);
  onlyAi = $derived(this.ctx.modeDef?.onlyAi ?? false);
  // Peek, açılış selamı ve tanıtım turu (greeter.svelte.ts): sürerken adanın boyunu o belirler.
  greeter = new Greeter(() => this.cursor.pointer('hover'));
  // Tanıtım turu ya da görünüm sorusu: ada mini boyunda açık durur, seçim yapılana kadar kapanmaz.
  tour = $derived(this.greeter.greeting === 'tour');
  // Yazma sahnesi (Özellikler → Yazma sahnesi + AI modülü). Kapanırsa açık sahne mini AI'ya döner.
  writeOn = $derived(this.features.writeScene && data.settings.modules.agents);
  // Arama çubuğu (F6, Özellikler → Arama çubuğu). Boyu içeriğe göre (sonuç satırı sayısı) SearchScene'den gelir.
  searchOn = $derived(this.features.quickSearch);
  searchH = $state(96);
  // Arama çubuğu mini genişliğin ~%88'i (Kullanıcı: biraz küçük).
  searchSize = $derived<Size>(themeOf(data.settings.appearance.layout).compact ? COMPACT : { w: Math.round(MINI.w * 0.88), h: this.searchH });
  /** Profil şeridi (views/ProfileStrip.svelte): açılmadan hemen önce istenen liste. Şerit kapanınca bırakılır. */
  strip = $state.raw<Shown | null>(null);
  stripSize = $derived<Size>(stripBox(this.strip?.list.length ?? 1));
  /** Şerit açıkken kısayola yeniden basınca seçimi ilerletir; şerit kendini buraya yazar. */
  stripNext: (() => void) | null = null;
  // Tema = düzen (K1): Kokpit'te AI tek sayfalı Kokpit grubunda, ayrıntıda alt sayfa satırı yok.
  layout = $derived(data.settings.appearance.layout);
  /** T2 Sekmeler teması: grup yok, her sekme tek simge; ada mini olmadan doğrudan panel açılır. */
  flat = $derived(themeOf(this.layout).groups === 'flat');
  /** Sade: küçük boy, sabit kısa çubuk, kalanı "…" ızgarasında (lib/sade.ts, views/sade/). */
  compact = $derived(themeOf(this.layout).compact);
  /** Sade çubuğu ve ızgarası; hesabı bağlı olmayan Mail ve GitHub görünmez. */
  sade = $derived.by(() => {
    const linked = (id: 'mail' | 'github') => !['off', 'needs_setup'].includes(sourceState(id).status);
    return compactBar(this.ctx.tabs.filter(t => (t !== 'mail' && t !== 'github') || linked(t)));
  });
  /** Sade'nin ilk sekmesi AI mı, Ana sayfa mı: aynı yuvanın iki yüzü. */
  atHome = $derived.by(() => this.compact && firstIsHome({ agents: this.ctx.agents.length, approvals: this.ctx.approvals.length, folded: this.ctx.folded.length, remote: Boolean(remote.state?.active && remote.state.state !== 'ended') }));
  compactView = (t: Tab): ViewKey => (t === 'ai' && this.atHome ? 'sadeHome' : (COMPACT_VIEWS[t] ?? 'sadeMore'));
  /** Isıtılacak parçalar: ilk sekmede ikisi de (geçiş beklemesin), AI modülü kapalıysa yalnız Ana sayfa. */
  compactViews = (t: Tab): ViewKey[] => (t !== 'ai' ? [this.compactView(t)] : data.settings.modules.agents ? ['sadeHome', 'sadeAI'] : ['sadeHome']);
  /** Ana sayfadaki "İş ekle": Bugün açılınca yeni iş satırı odaklanır. */
  addTodo = false;
  /** Küçük karta sığmadığı ekranda ölçülen istek (SadeAI). */
  unfit = $state<string | null>(null);
  /** İsteği küçük ekranda eksiksiz okunamayan bölümler büyük açılır, cevaplanınca küçülür: AI'nın öndeki izni ve
   *  Zody'nin cevap bekleyen kartı (iş, birleştirme, onay). */
  #aiBig = $derived.by(() => {
    const first = this.compact ? this.ctx.approvals[0] : undefined;
    return first !== undefined && (first.id === this.unfit || !fitsSmall(first));
  });
  #zodyBig = $derived.by(() => {
    const m = this.compact ? chat.messages.at(-1) : undefined;
    return m !== undefined && [m.card, m.job, m.merge, m.save, m.watch].some(c => c?.state === 'waiting');
  });
  big = $derived<Tab[]>([...(this.#aiBig ? ['ai' as const] : []), ...(this.#zodyBig ? ['zody' as const] : [])]);
  /** Piksel teması: kare çizim (Px, Zody, PixelGround). Bileşenler bağlamdan okur (lib/pixel-look.ts). */
  pixel = $derived(themeOf(this.layout).tone !== null);
  pixelTone = $derived(pixelToneById(data.settings.appearance.pixelTone));
  /** Sekmeler teması (Sabitlenenler modülü açıksa): sabitlenen uygulamalar üst çubuğun sağında, her açık sekmede (TabsBar). */
  pinApps = $derived(this.flat && pinsOn(data.settings.modules) ? (data.settings.apps ?? []) : []);
  /** Sekmeler › Açılış ekranı "Karşılama Ekranı" (Görünüm; yalnız bu temada): ilk sekme AI ayrıntısı yerine karşılama
   *  (mini AI sahnesi) açar; tıklayınca ayrıntı. Varsayılan "AI Yöneticisi" (eski davranış). */
  welcome = $derived(this.flat && !this.compact && data.settings.appearance.tabsHome === 'welcome');
  // Kokpit (K2): kapalı hapta oturum başına nokta ve Gelenler'de okunmamış sayısı (K4). Minimal modda yok.
  cockpitPill = $derived(themeOf(this.layout).home === 'cockpit' && data.settings.modules.agents);
  pillDots = $derived(this.cockpitPill ? sessionDots(this.ctx.agents) : []);
  pillAway = $derived(this.cockpitPill ? away() : 0);
  // Kurulum listesi yarıda kaldı: hapta mor nokta, göz atmada "Kuruluma devam et" (yalnız Kokpit).
  setupLeft = $derived.by(() => {
    const prefs = data.settings.island;
    const state = setupState({ rows: prefs.setup, name: data.settings.appearance.name, linked: false });
    return setupDot({ pending: prefs.setupPending, complete: state.complete, cockpit: this.cockpitPill }) ? SETUP_ROWS.length - state.count : 0;
  });
  // Kokpit teması (K3): AI'nın evi Kokpit. Onay, bildirim ve çentikten gelen "AI" isteği Kokpit minisini açar.
  cockpitHome = $derived(this.ctx.tabs.includes('cockpit'));
  // G12: Tam / Az / Kapalı. `reduce` (Kapalı) eski davranıştır; Az yalnız süreleri kısaltır ve kademeyi kaldırır.
  #osReduce = osReducedMotion();
  motion = $derived(motionLevel(data.settings.island, this.#osReduce));
  eq = $derived(eqLive(data.settings.island, this.motion));
  reduce = $derived(this.motion === 'off');
  less = $derived(this.motion === 'less');
  /** Ada üstte değil Dock'taki Zody'nin yanında durur (Ayarlar › Dock › "Zody'yi Dock'ta aç"). Yeri Rust seçer: Dock
   *  kapalıysa ya da çöktüyse üste döner. */
  dock = $state(false);
  // Onay kısayolları yalnız karar verilebilir bir kart ekrandayken etkin: Rust o sürece tuşları kaydeder.
  visible = $state(true);

  notch: NotchState;
  calls: CallsState;
  notices: Notices;
  stage: Stage;
  cursor: Cursor;
  router: Router;
  warm: Warmup;
  glass: IslandGlass;
  winter: WinterShow;

  greetSize = $derived.by(() => this.greeter.size(this.island.level, this.notch.on, this.greeter.greeting === 'winter' ? !this.winter.on : this.notch.urgentOn, this.dock));
  /** Kokpit uyanışı (K5) çentiğin canlı hapı yerine çizilir. */
  oobeOn = $derived.by(() => this.greeter.greeting === 'oobe' && this.island.level === 0 && !this.notch.urgentOn);
  wakeOn = $derived.by(() => this.greeter.greeting === 'wake' && this.island.level === 0 && !this.notch.urgentOn);
  /** Mikrofon ve kamera noktası (Ayarlar › Ada, lib/privacy.ts): turuncu, yeşil ya da ikisi birden mavi; null: kullanım yok. */
  privacy = $derived(privacyTone());
  /** Noktanın yeri: hapın sağ ucu, açık adanın üst çubuğu; ikisi de yoksa (kart, gösterge, arama) adanın sağ köşesi. */
  privacyAt = $derived.by((): 'pill' | 'bar' | 'corner' | null => {
    if (!this.privacy) return null;
    const { island, notch: n } = this;
    if (island.level > 0) return this.tour || island.search || island.write || island.profiles ? 'corner' : 'bar';
    if (this.greetSize || this.stage.on || !n.on || n.osdOn || n.chargeOn || n.remoteOn || n.view.notice?.finish) return 'corner';
    return n.peekKey && n.peekKey !== 'notice' ? 'corner' : 'pill';
  });
  // Boy aynıysa aynı nesne döner: çalan şarkının saniyesi boyu yeniden hesaplatır, şekil geçişi ve kar baştan başlamasın.
  #lastSize: Size = HIDDEN;
  size = $derived.by(() => {
    const next = this.stage.on ? this.stage.box : this.greetSize ?? (this.island.profiles ? this.stripSize : this.island.search ? this.searchSize : this.island.write ? this.writeSize : sizeFor(this.island.level, this.tab, this.notch.size ?? (this.dock ? HIDDEN : null), this.layout, this.miniExtra, this.homeSize));
    if (next.w !== this.#lastSize.w || next.h !== this.#lastSize.h) this.#lastSize = next;
    return this.#lastSize;
  });
  // Tek sahne mini ada (Faz 2, lib/scene.ts): bir anda tek sahne, geri kalanı renksiz alt satır.
  sceneIn = $derived.by((): SceneInput => {
    const f = data.settings.features;
    const hubbed = hubOn();
    return {
      approvals: this.ctx.approvals.length,
      remote: Boolean(remote.state?.active && remote.state.state !== 'ended'),
      agents: this.ctx.agents,
      selected: data.selected,
      music: this.ctx.music,
      mail: hubbed && f.sourceMail ? sourceState('mail').badge : 0,
      github: hubbed && f.sourceGithub ? sourceState('github').badge : 0,
      now: Math.max(data.minute, Date.now()),
    };
  });
  miniScene = $derived(pickScene(this.sceneIn));
  sceneDock = $derived(dockItems(this.sceneIn, this.miniScene));
  // Z3 ilk açılan alan (lib/glance.ts): sahnenin altında kısa satırlar; yalnız mini AI'da ve temada Dots yeri
  // varken (Zody, Saat). Kapalı modülün verisi girmez. Ada boyu satır başına uzar (sizeFor `extra`).
  /** R2 liste kipi: iki ya da daha çok canlı oturum varken hepsi kendi satırında, hero küçük (lib/glance.ts). */
  /** Karşılamada mini menü (Özellikler, varsayılan kapalı): Zody temasında ilk ekran küçük Kaynaklar menüsü; satırlar
   *  ve İşlerim şeridi o an yok (oturumlar menünün karolarında). Onay ve uzaktan sahnesi aynen kalır. */
  menu = $derived.by(() => Boolean(this.notch.dotsSlot) && menuOn(data.settings.features.miniMenu, this.miniScene));
  rows = $derived.by(() => Boolean(this.notch.dotsSlot) && !this.menu && rowsMode(this.miniScene, this.ctx.agents, this.sceneIn.now));
  glance = $derived.by((): GlanceLine[] => {
    if (!this.notch.dotsSlot || this.menu) return [];
    const m = data.settings.modules;
    const today = this.ctx.today;
    return glanceLines({
      scene: this.miniScene,
      agents: this.ctx.agents,
      all: this.rows,
      todos: todoListOn(m) ? (today?.todos ?? null) : null,
      events: m.agenda ? (today?.events ?? null) : null,
      now: this.sceneIn.now,
    });
  });
  /** R2 İşlerim şeridi: Zody'nin işleri. J1 doldurana kadar boş (şerit görünmez). */
  jobs = $state<JobChip[]>([]);
  /** Z4 müzik şeridi: aynı koşulla (temada Dots yeri) ilk açılan alanın ikinci bölümü. Modül kapalıysa ctx.music null. */
  musicStrip = $derived.by(() => Boolean(this.notch.dotsSlot) && musicStripOn(this.miniScene, this.ctx.music));
  /** Mini AI'nın satırlar, İşlerim ve müzik şeridi için ek boyu (yalnız seviye 1 AI'da; liste kipinde eksi olabilir). */
  /** Sekmeler › Karşılama Ekranı kartları (views/HomeView.svelte, lib/home.ts): karşılama seçiliyken AI minisinin
   *  yerine çizilir. Onay ve uzaktan kontrol sahnesinde mini AI kalır (tek iş tam ekranda). */
  homeCards = $derived(this.welcome && this.miniScene.kind !== 'approval' && this.miniScene.kind !== 'remote');
  homeSize = $derived<Size | null>(this.homeCards ? HOME_SIZE : null);
  miniExtra = $derived(
    this.homeCards || this.compact
      ? 0
      : glanceHeight(this.glance, this.rows) + (this.jobs.length && !this.menu ? JOBS_STRIP_H : 0) + (this.musicStrip ? MUSIC_STRIP_H : 0),
  );
  /** Yazma sahnesi Sade'de de kendi boyunda (içeriği küçük ekrana sığmaz). */
  writeSize = $derived<Size>(this.compact ? MINI : sizeFor(1, 'ai', null, this.layout, this.miniExtra, this.homeSize));
  /** Sade'nin küçük ekranlarındaki renk ışığı (views/sade/SadeGlow.svelte). Başka temada null. */
  glow = $derived.by((): Glow | null => {
    const { island, ctx } = this;
    if (!this.compact || island.level !== 1 || this.tour || island.write || island.profiles) return null;
    const view = island.search ? 'search' : this.tab === 'ai' && this.atHome ? 'home' : this.tab;
    return glowOf(view, { agents: ctx.agents, approvals: ctx.approvals.length, meters: ctx.meters, mode: ctx.modeRun && (ctx.modeDef?.color ?? null) });
  });
  glowDim = $derived.by(() => this.glow !== null && this.glass.shot !== null && brightShot(this.glass.shot.rgba));
  // Renk alanı (sade tasarım B, Faz 1): yalnız AI bölümü, dosya rafı ve Medya › Çalan, ada açıkken. Onay sarı (AI mini
  // ve ayrıntı, raf); rafa sürüklerken hafif vurgu; AI ayrıntısında (Kaynaklar'ın Mail/GitHub ayrıntısı açık
  // değilken) çalışıyor turuncu, bitti yeşil, hata kırmızı. Boşta alan yok; alan varken kartlar koyulaşır (.lit).
  field = $derived.by((): { state: FieldState; strength: number } | null => {
    const { island, tab, ctx } = this;
    if (island.level === 0 || this.tour || island.search || island.profiles) return null;
    // Sade küçük ekranında renk alanı yok; büyüyen onay ekranında Sekmeler'deki gibi.
    if (this.compact && island.level === 1) return null;
    // Medya › Çalan: renk alanı kapak renginden (--st-music, --cover kancası); yalnız çalarken.
    if (tab === 'music') return island.level === 2 && ctx.music?.playing ? { state: 'music', strength: 0.9 } : null;
    if (tab !== 'ai' && tab !== 'shelf') return null;
    if (island.level === 1 && tab === 'ai' && !island.write) {
      // Mini menünün ve karşılama ekranının kendi kartları var; renk alanı altında kalmaz.
      if (this.menu || this.homeCards) return null;
      const s = sceneField(this.miniScene);
      return s ? { state: s, strength: 1 } : null;
    }
    if (ctx.approvals.length) return { state: 'approval', strength: 1 };
    if (tab === 'shelf' && data.shelfDrag !== null) return { state: 'shelf', strength: 0.5 };
    if (tab === 'ai' && (island.level !== 2 || hub.detail)) return null;
    if (ctx.mood === 'working') return { state: 'working', strength: 1 };
    if (ctx.mood === 'done') return { state: 'done', strength: 1 };
    if (ctx.mood === 'error') return { state: 'error', strength: 0.8 };
    return null;
  });
  // Sistem sayaçları yalnız Bilgisayar bölümü (ya da Saat'teki Bilgisayar kartı, yalnız CPU/RAM) ekrandayken okunur.
  #clockPc = $derived(this.tab === 'clock' && this.island.level === 2 && data.settings.clock.cards.includes('pc'));
  #systemWatch = $derived<0 | 1 | 2>(
    !data.settings.modules.system || this.island.level === 0 ? 0 : this.tab === 'pc' ? (this.island.level === 2 ? 2 : 1) : this.#clockPc ? 1 : 0,
  );
  // Uyku: ada açılınca ya da ajan/müzik/onay durumu değişince sayaç baştan başlar. Anahtar bir dize
  // olduğundan Zody'nin kendi uykuya geçmesi (ctx.mood) bu etkiyi tetiklemez.
  #activityKey = $derived(
    `${this.island.level}|${this.ctx.approvals.length}|${this.ctx.music?.playing ?? '-'}|${this.ctx.agents.map(a => a.status).join()}`,
  );
  #keyTarget = $derived.by(() => {
    const first = this.ctx.approvals[0];
    const { island, tab } = this;
    return this.visible && island.level >= 1 && (tab === 'ai' || (tab === 'cockpit' && island.level === 1)) && !island.write && !island.search && !island.profiles && first?.actionable && first.kind === 'permission' ? first.id : null;
  });

  constructor() {
    // "Son bıraktığım": bölüm uygulama yeniden açılınca da hatırlansın.
    $effect(() => {
      if (data.settings.island.hover === 'last') saveTab(this.island.tab);
    });
    this.notch = new NotchState(this);
    this.notices = new Notices(this);
    this.stage = new Stage(this);
    this.cursor = new Cursor(this);
    this.router = new Router(this);
    this.calls = new CallsState(this);
    this.warm = new Warmup(this);
    this.glass = new IslandGlass(this);
    this.winter = new WinterShow(this);
    // K2 açılış selamının yanındaki tek bilgi: onay bekliyorsa o, yoksa bugünkü sıradaki plan (saatli).
    $effect(() => {
      if (this.greeter.greeting !== 'hello') return;
      const now = new Date(Math.max(data.minute, Date.now()));
      const occ = this.ctx.today ? nextPlan(this.ctx.today.events, now, { allDay: false }) : null;
      const next = occ && occ.start !== null && occ.date === isoDay(now) ? { time: hm(occ.start), title: occ.event.title } : null;
      this.greeter.info = helloInfo({ approvals: this.ctx.approvals.length, next });
    });
    // Dock'un Zody modülü (D7): oturum noktaları, onay, müzik, sıradaki plan. Yalnız görünen bir şey değişince çağrı.
    linkDock(() => {
      const now = new Date(Math.max(data.minute, Date.now()));
      const occ = this.ctx.today ? nextPlan(this.ctx.today.events, now, { allDay: false }) : null;
      const next = occ && occ.start !== null && occ.date === isoDay(now) ? { time: hm(occ.start), title: occ.event.title } : null;
      return { agents: this.ctx.agents, approvals: this.ctx.approvals.length, music: Boolean(this.ctx.music?.playing), next };
    });
    $effect(() => {
      if (this.island.write && !this.writeOn) untrack(() => this.send({ type: 'back' }));
    });
    // Mail sekmesi açılınca (tüm temalar) bağlıysa kendiliğinden yenilenir; en çok 30 sn'de bir (lib/sources).
    $effect(() => {
      if (this.island.level > 0 && this.tab === 'mail' && !this.island.write && !this.island.search && !this.island.profiles) untrack(() => mailOpened());
    });
    // Sade: sığmayan istek gelince ada büyür, cevaplanınca küçülür. Tema değişince de seviye yeniden bulunur.
    $effect(() => {
      void [this.big, this.compact];
      untrack(() => this.send({ type: 'fit' }));
    });
    // Özellik kapanırsa açık arama çubuğu da kapanır.
    $effect(() => {
      if (this.island.search && !this.searchOn) untrack(() => this.send({ type: 'back' }));
    });
    $effect(() => {
      if (!this.warm.shown.profiles && !this.island.profiles) this.strip = null;
    });
    // "Dünden kalanı hatırla" kapanınca gösterilen kopya da düşer (dosyayı Rust siler).
    $effect(() => {
      if (!recallOn()) untrack(() => clearRecall());
    });
    // Biten/duran turlar (yalnız bellekte; selam satırı, Gelenler ve haptaki rozet). Tema Kokpit'e geçince de sayılır.
    $effect(() => {
      if (!this.cockpitPill) return;
      const fresh = trackDone(this.ctx.agents);
      // "Dünden kalan" (recall.svelte.ts): yalnız yeni biten turlar, izin varsa diske.
      if (fresh.length) untrack(() => rememberDone(fresh, this.ctx.agents));
    });
    $effect(() => this.greeter.sync(data.settings.island.welcomed));
    // Tema: ayarlar değişince (settings://changed) ada da yeniden boyanır.
    $effect(() => applyTheme(data.settings.appearance.theme, data.settings.appearance.surface, data.settings.appearance.layout, data.settings.appearance.pixelTone));
    // Kapaktan renk (özellik): kapak değişince bir kez hesaplanır; kapalıyken renk silinir.
    $effect(() => {
      const on = data.settings.features.coverTint && data.settings.modules.music;
      void applyCoverTone(data.artUrl, on);
    });
    $effect(() => setSystemWatch(this.#systemWatch));
    $effect(() => {
      void this.#activityKey;
      untrack(noteActivity);
    });
    $effect(() => {
      const target = this.#keyTarget;
      data.keyTarget = target;
      void call('shortcuts_arm', { target });
    });
  }

  send = (asked: IslandInput) => {
    const island = this.island;
    const input = this.compact && 'tab' in asked && asked.tab ? { ...asked, tab: compactTab(asked.tab) } : asked;
    const next = step(island, input, this.flat, this.welcome, this.compact ? { big: this.big } : null);
    if (next.level > 0) this.greeter.cancel();
    if (next.level !== island.level || next.tab !== island.tab || next.write !== island.write || next.search !== island.search || next.profiles !== island.profiles) this.island = next;
  };
  /** Yapılacaklar'ın ayrı sekmesi kapalıysa liste Bugün'dedir. */
  pick = (t: Tab) => this.send({ type: 'tab', tab: t === 'todos' && !this.ctx.tabs.includes('todos') ? 'today' : t });
  open = () => this.send({ type: 'open' });
  /** İşlerim şeridinden bir iş: Ayarlar'daki Defter sayfası o işle açılır (kimlik ortak localStorage'dan). */
  openJob = (id: string) => openDefter(id);
  back = () => this.send({ type: 'back' });
  /** Göz atmadaki "Kuruluma devam et": liste kapalı adada durur, bu yüzden önce ada kapanır ve kapanışı hemen bildirilir.
   *  Yoksa fare adadan çıkınca gelen kapanış, listeye yazılırken klavyeyi geri alırdı. */
  continueSetup = () => {
    this.send({ type: 'outside' });
    flushSync();
    this.greeter.beginTour();
  };
  /** Kokpit'te (K3) "AI" isteği Kokpit'e gider; AI ayrıntısı yalnız açıkça istenince (kart, dosya, soru formu). */
  home = (t: Tab): Tab => (this.cockpitHome && t === 'ai' ? 'cockpit' : t);

  /** onMount: ayarlar, olay dinleyicileri ve açılış işleri; dönen işlev hepsini bırakır. */
  mount(): () => void {
    // Selam ve uyanış adanın yeri bilinince başlar. Sorulurken yer değişirse olaydaki yer geçerlidir.
    let told = false;
    const placed = on<{ dock: boolean }>('island://place', p => {
      told = true;
      this.dock = p.dock;
    });
    const place = call<boolean>('island_place').then(dock => {
      if (!told) this.dock = dock === true;
    });
    void Promise.all([loadSettings(), place]).then(() => {
      this.greeter.start();
      void this.notices.checkUpdated().then(() => this.winter.start());
      void this.notices.remoteStartupNote();
      // Selam kararı (greeter.start) verildikten sonra: prewarm selamın bitmesini bekler.
      void this.warm.prewarm();
      // İşlerim şeridi: Defter ilk kez burada okunur (boşsa şerit çizilmez).
      if (inTauri) void call<JobChip[]>('jobs_chips').then(c => c && (this.jobs = c));
    });
    const { cursor, notices, router } = this;
    const stops = [
      placed,
      store.watchSettings(),
      store.watchAgents(),
      store.watchMusic(),
      store.watchSystem(),
      store.watchToday(),
      store.watchLimits(),
      watchSources(),
      store.watchShelf(cursor.shelfDragged),
      // Şarj anı gösterildiyse takma/çıkarma kısa notu çıkmaz (aynı olay iki kez anlatılmasın).
      store.watchPower((before, after) => {
        if (!this.notch.chargeChanged(before, after)) notices.batteryChanged(before, after);
      }),
      // Ada odak almadığından klavye ve dışarı tıklama olaylarını Rust iletir.
      on<{ kind: string }>('island://pointer', p => cursor.pointer(p.kind)),
      on<{ visible: boolean }>('island://visibility', p => {
        this.visible = p.visible;
        if (!p.visible) this.send({ type: 'hide' });
      }),
      on<{ action: string; id: string | null }>('island://shortcut', p => router.shortcut(p.action, p.id)),
      on<boolean>('island://sound', notices.soundToggled),
      on('cember://copied', notices.promptCopied),
      on<VolumeOsd>('volume://osd', this.notch.volumeOsd),
      store.watchTasks(notices.taskFailed),
      watchRemote(),
      on('island://winter', () => void this.winter.preview()),
      watchWinNotes(notices.winNote),
      watchPrivacy(),
      watchCalls(),
      watchChat(),
      watchSaved(),
      on<JobsChanged>('jobs-changed', p => {
        this.jobs = p.chips;
        notices.jobEnded(p.ended);
        if (p.ended?.ok && p.ended.next) offerTodo(p.ended.next);
      }),
      on<MergeAsk>('zody://merge-ask', ask => {
        askMerge(ask);
        notices.mergeAsked();
      }),
      on<WatchFound>('zody://watch-found', f => {
        watchFound(f);
        notices.watchFound(f);
      }),
    ];
    if (!inTauri) stops.push(this.#browserPreview());
    return () => {
      this.warm.stop = true;
      stops.forEach(stop => stop());
    };
  }

  // Tarayıcı önizlemesi (pnpm dev): dışarı tıklama ve Esc DOM'dan gelir.
  #browserPreview(): () => void {
    // Konsoldan deneme: ada.notices.winNote({ ... }), ada.notices.show({ ... }), adaPrivacy([{ app: 'Zoom', kind: 'mic', since: null }]).
    if (import.meta.env.DEV) Object.assign(window, { ada: this, adaData: data, adaPrivacy: showPrivacy, adaCalls: showCalls, adaRinging: showRinging });
    const down = (e: PointerEvent) => {
      if (!(e.target as Element).closest('.island')) this.cursor.pointer('outside');
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') this.cursor.pointer('escape');
      // Varsayılan kısayolların önizlemesi (gerçek uygulamada Rust kaydeder).
      const action = e.ctrlKey && e.altKey ? ({ z: 'toggle', y: 'write', o: 'approval', t: 'terminal', p: 'profiles', enter: 'approve', backspace: 'deny' } as Record<string, string>)[e.key.toLowerCase()] : undefined;
      if (action) this.router.shortcut(action, action === 'approve' || action === 'deny' ? data.keyTarget : null);
    };
    document.addEventListener('pointerdown', down);
    document.addEventListener('keydown', key);
    return () => {
      document.removeEventListener('pointerdown', down);
      document.removeEventListener('keydown', key);
    };
  }
}
