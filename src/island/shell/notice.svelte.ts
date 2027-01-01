// Ada bildirimleri (Island kabuğunun parçası, DERIN 4.4): onay/bitti/hata, plan ve Bitiş, kısa notlar (pil, site, özet,
// sürüm, ses), bekleme hatırlatması ve diğer oturum göz atması. Hepsi tek sırada bekler (lib/notice-queue.ts); burada
// kaynaklar sıraya eklenir ve öndekinin süresi sayılır. Kartı shell/stage.svelte.ts yönetir.
import { untrack } from 'svelte';
import { getVersion } from '@tauri-apps/api/app';
import { call, inTauri, on } from '../../lib/ipc';
import { agentEvents, batteryNote, dueReminder, FLASH_MS, holdsResult, noticeFor, pushHeld, updateNote, type AgentEvent, type Notice, type Toast } from '../../lib/notice';
import { approvalKey, dropWhere, enqueue, HOLD_MS, INSTANT_STALE_MS, lineUp, LONG_HOLD_MS, noticeOf, RESUME_MS, rowOf, settleEntry, type Entry, type Incoming } from '../../lib/notice-queue';
import { MAX_ROWS } from '../../lib/notice-card';
import { deniedAgent, deniedLeft, deniedText } from '../../lib/agent-hold';
import { heldView } from '../../lib/live';
import { doneToday, recordDone } from '../../lib/morning';
import { nudgeFor } from '../../lib/nudge';
import { dayKey, drankLine, WATER_DONE_MS, WATER_LATER_MS, WATER_SHOW_MS, waterBehind, waterDetail, waterDue, waterToast } from '../../lib/water';
import { RESUMED } from '../../lib/tone';
import { endedNote, watchText, type JobsChanged, type WatchFound } from '../../lib/jobs';
import { SITE_RED_MS, siteNote, type SiteDown } from '../../lib/sites';
import { weekKey, weeklyNote } from '../../lib/usage';
import { data, loadUsage, onDue, saveSettings } from '../../lib/store.svelte';
import { metersOn, type AgentStatus, type ApprovalRequest, type Battery, type TaskFailed } from '../../lib/types';
import { allowed, messageEntry } from '../../lib/messages';
import type { WinNote } from '../../lib/win-notes.svelte';
import { winterNext } from '../../lib/winter';
import type { IslandShell } from './shell.svelte';

const REMIND_MS = 8000;
/** Rahatsız etme açıkken bekleyen varsa bu aralıkla yeniden bakılır. */
const QUIET_CHECK_MS = 15_000;
const TOAST_MS = 2500;
// G5 diğer oturum göz atması: ada açıkken başka bir oturum bitince/hata verince 2 sn adı ve rengi görünür,
// açık ekran değişmez. Tıklayınca o oturum açılır. Zamanlayıcı yalnız gösterim sürerken var.
const GLANCE_MS = 2000;
// Pazartesi özeti: gösterilen hafta bu pencerenin deposunda tutulur.
const RECAP_KEY = 'zodyvel.weeklyRecap';
// Z8: son dürtmenin anı (saatte birden sık değil; yeniden açılışta da korunur).
const NUDGE_KEY = 'zodyvel.nudgeAt';
// Su ve mola: son su notunun anı (yeniden açılışta da korunur; sayı değil, yalnız zaman).
/** Son su hatırlatmasının ya da son içilen bardağın anı. */
const WATER_KEY = 'zodyvel.waterAt';
/** "15 dk sonra" denince yeniden sorulacak an. */
const WATER_LATER_KEY = 'zodyvel.waterLater';

const stored = (key: string): number | null => {
  try {
    return Number(localStorage.getItem(key)) || null;
  } catch {
    return null;
  }
};
/** Küçük bir anı saklar (null: siler). Yazılamazsa false. */
const keep = (key: string, at: number | null): boolean => {
  try {
    if (at === null) localStorage.removeItem(key);
    else localStorage.setItem(key, String(at));
    return true;
  } catch {
    return false;
  }
};

/** Açık mod "yalnız AI bildirimleri" dese de geçen notların sekmeleri. */
const AI_TABS = new Set(['ai', 'zody', 'cockpit']);

/** Rahatsız etme'de de çıkanlar: kullanıcının kurduğu süre, mod ve plan; bastığı tuşun cevabı; içilen suyun teşekkürü. */
const passes = ({ src }: Pick<Entry, 'src'>): boolean =>
  src.type === 'timer' || src.type === 'mode' || src.type === 'event' || (src.type === 'toast' && Boolean(src.toast.quick || src.toast.denied || src.toast.finish?.kind === 'water'));

export class Notices {
  #s: IslandShell;
  /** Bekleyen ve oturan bildirimler, geliş sırasıyla. Onay istekleri burada değil: kaynakları ctx.approvals. */
  entries = $state.raw<Entry[]>([]);
  /** Kartı gösterilmiş istekler: araca düşünce (süre doldu) yeniden büyümez, çentikte Zody gözleri olarak bekler. */
  #seenAsks = $state.raw<ReadonlySet<string>>(new Set());
  #now = $derived(Math.max(data.minute, Date.now()));
  #lateAfter = $derived.by(() => (this.#s.features.waitAlert ? this.#s.features.waitAlertMin : null));
  #late = (r: ApprovalRequest) => this.#lateAfter !== null && Math.floor((this.#now - r.createdAt) / 60_000) >= this.#lateAfter;
  /** Şu an gösterilebilecekler: kapalı modülünkiler ve "yalnız AI bildirimleri" sürerken planlar bekler, silinmez. */
  #live = $derived.by(() => {
    const m = data.settings.modules;
    const onlyAi = this.#s.onlyAi;
    return this.entries.filter(({ src }) =>
      src.type === 'event' ? m.agenda && !onlyAi : src.type === 'mode' ? m.modes : src.type === 'timer' ? (src.done.focus ? m.modes : metersOn(m)) : true,
    );
  });
  // Rahatsız etme açıkken kart çıkmaz: bildirimler sırada, onaylar çentikte küçük bekler. Kullanıcının kendi kurduğu
  // şeyler (Zodymetre, mod, plan saati) ve bastığı tuşun cevabı yine çıkar. Windows'a yalnız yeni bir şey gelince ve
  // bekleyen varken sorulur; cevap gelene kadar yeni gelen gösterilmez.
  quiet = $state(false);
  #asking = $state(false);
  #askTurn = 0;
  /** Rahatsız etme'ye bakıldıktan sonra gösterilebilecek istekler. */
  #checked = $state.raw<ReadonlySet<string>>(new Set());
  /** Kullanıcının küçülttüğü istekler. */
  #small = $state.raw<ReadonlySet<string>>(new Set());
  /** Kullanıcının öne aldığı bildirim ya da geri açtığı istek. */
  #first = $state<string | null>(null);
  /** Ekrandaki kart: Rahatsız etme sonradan açılsa da süresini tamamlar. */
  #shown = $derived.by(() => (this.#s.stage.leaving ? null : (this.#s.stage.card?.key ?? null)));
  #open = $derived.by(() => {
    if (!this.quiet && !this.#asking) return this.#live;
    return this.#live.filter(e => e.settled || passes(e) || e.id === this.#first || e.id === this.#shown);
  });
  #isShown = (r: ApprovalRequest) => this.#shown !== null && (this.#shown === approvalKey(r, false) || this.#shown === approvalKey(r, true));
  #asks = $derived.by(() =>
    this.#s.ctx.approvals.filter(r => r.id === this.#first || (!this.#small.has(r.id) && (this.#isShown(r) || (!this.quiet && (!inTauri || this.#checked.has(r.id)))))),
  );
  #line = $derived.by(() => lineUp({ entries: this.#open, approvals: this.#asks, seen: this.#seenAsks, late: this.#late, now: Date.now(), first: this.#first }));
  /** Küçük bekleyen istekler: küçültülenler ve Rahatsız etme'de gelenler. */
  #smallAsks = $derived.by(() => this.#s.ctx.approvals.filter(r => r.actionable && !this.#asks.includes(r) && (this.quiet || this.#small.has(r.id))));
  /** Rahatsız etme bitince gösterilecek bildirim sayısı (boştaki hapta "3 sırada"). */
  parked = $derived.by(() => (this.quiet ? this.#live.filter(e => !e.settled && !this.#open.includes(e)).reduce((n, e) => n + 1 + e.folded, 0) : 0));
  #smallNotice = $derived.by((): Notice | null => {
    const r = this.#smallAsks[0];
    if (!r) return null;
    return { key: `small:${r.id}`, mood: 'attention', title: `${r.project} bekliyor`, detail: '', tab: 'ai', more: this.#smallAsks.length - 1 + this.parked, small: { id: r.id, until: r.expiresAt } };
  });
  /** Kullanıcının kartta ya da ayrıntıda gördüğü engeller: işaret bir daha çıkmaz, işlem ayrıntıda durur. */
  #deniedSeen = $state.raw<ReadonlySet<number>>(new Set());
  /** 2B: otomatik mod bir işlemi engelledi. Kart ve ses yok; kapalı adada yalnız işaret. */
  #deniedMark = $derived.by((): Notice | null => {
    const a = deniedAgent(this.#s.ctx.agents, this.#deniedSeen);
    return a ? this.#deniedNotice(a) : null;
  });
  #deniedNotice(a: IslandShell['ctx']['agents'][number]): Notice {
    const left = deniedLeft(a).length;
    return { key: `denied:${a.id}`, mood: 'attention', title: a.project, detail: left ? deniedText(left) : 'Yeniden denemesi istendi', tab: 'ai', more: 0, denied: { session: a.id } };
  }
  /** Köşedeki "+N sırada". */
  waiting = $derived(this.#line.waiting);
  /** Kartta gösterilen onay isteği (düğmeler bunu cevaplar). */
  request = $derived(this.#line.top?.kind === 'approval' ? this.#line.top.request : null);
  #texts = $derived.by(() => ({ warm: this.#s.features.warmNotices, doneSummary: this.#s.features.doneSummary }));
  #top = $derived.by((): Notice | null => {
    const top = this.#line.top;
    if (!top) return null;
    if (top.kind === 'entry') {
      const n = noticeOf(top.entry, this.#texts);
      // Engellenenler kartı açıkken sayı canlıdır.
      const a = n.denied && this.#s.ctx.agents.find(x => x.id === n.denied?.session);
      return a?.denied?.length ? this.#deniedNotice(a) : n;
    }
    return noticeFor({ approvals: [top.request], ...this.#texts, lateAfterMin: this.#lateAfter, now: this.#now });
  });
  /** Gösterimi bitmiş ama kalması gerekenler (araçta bekleyen onay, plan, Bitiş, bekleyen sonuç); sıra boşken çentikte. */
  #rest = $derived.by((): Notice | null => {
    const settled = this.#live.filter(e => e.settled).map(e => e.src);
    const events = settled.flatMap(x => (x.type === 'event' ? [x.due] : []));
    // Cevap bekleyen Bitiş kartı plandan önce gelir: planın gözleri çentikte durur, kart cevaplanınca görünür.
    const timerDone = settled.flatMap(x => (x.type === 'timer' ? [x.done] : [])).at(-1) ?? null;
    const modeDone = settled.flatMap(x => (x.type === 'mode' ? [x.done] : [])).at(-1) ?? null;
    const event = timerDone || modeDone ? undefined : events.at(-1);
    const fresh = new Set(this.entries.flatMap(e => (e.src.type === 'held' && !e.settled ? [e.src.held.key] : [])));
    return noticeFor({
      approvals: this.#s.ctx.approvals.filter(r => !r.actionable),
      eventDue: event ? { ...event, more: event.more + events.length - 1 } : null,
      timerDone,
      modeDone,
      held: this.#s.features.resultHold ? data.held.filter(h => !fresh.has(h.key)) : [],
      ...this.#texts,
      lateAfterMin: this.#lateAfter,
      now: this.#now,
    });
  });
  /** Cevap bekleyen Bitiş kartı küçültülmüş onaydan önce gelir: hap kartı örtmesin. */
  notice = $derived.by(() => {
    if (this.#top) return this.#top;
    const kind = this.#rest?.finish?.kind;
    return kind === 'meter' || kind === 'mode' ? this.#rest : (this.#smallNotice ?? (this.#s.ctx.approvals.length ? null : this.#deniedMark) ?? this.#rest);
  });
  /** Bir bildirim yer tutuyor (engel işareti sayılmaz: sessizdir, su ve moral notunu bekletmez). */
  #taken = $derived.by(() => this.notice !== null && !this.notice.denied);
  /** Sırası gelmiş, süresi dolmamış bildirim (ya da cevap bekleyen onay). */
  fresh = $derived(this.#top !== null);
  /** Kart olarak çizilen (shell/stage.svelte.ts): sıradaki bildirim; Bitiş kartı cevaplanana kadar. Minimal modda yalnız
   *  düğmeli kartlar, diğer olayları gözler anlatır. */
  large = $derived.by((): Notice | null => {
    const n = this.notice;
    if (!n || (this.#s.notch.minimal && !n.finish)) return null;
    return this.fresh || n.finish?.kind === 'meter' || n.finish?.kind === 'mode' ? n : null;
  });
  /** Çentikte küçük duran bildirim: Zody gözleri ya da bekleyen sonucun hapı (fareyle gelince Uygula/Vazgeç kartı). */
  notchNotice = $derived.by(() => (this.large ? null : heldView(this.notice, this.fresh || this.#s.notch.peekKey === 'notice')));

  /** Listede (+N sırada) gösterilecekler. */
  rows = $derived.by(() => (this.#s.stage.mode === 'list' ? this.#line.rest.slice(0, MAX_ROWS).map(t => rowOf(t, this.#texts)) : []));

  // Süre: yalnız bildirim gerçekten görünürken ve fare üstünde değilken sayılır (tam ekranda, ada açıkken durur).
  // Yanıt bekleyen onayın süresi yoktur.
  hold = $derived.by(() => {
    const top = this.#line.top;
    return !top ? null : top.kind === 'entry' ? top.entry.hold : top.request.actionable ? null : LONG_HOLD_MS;
  });
  // Kullanıcı masada değilken de durur: ekrandaki kart yerinde kalır, sıradakiler dönüşü bekler.
  away = $state(false);
  #awayBusy = false;
  ticking = $derived.by(() => {
    if (this.away || this.hold === null || !this.notice) return false;
    const { stage, notch, island, visible } = this.#s;
    if (this.large) return stage.card?.key === this.large.key && !stage.leaving && !stage.hover && stage.mode !== 'write';
    return island.level === 0 && visible && !stage.covered && notch.peekKey !== 'notice';
  });
  /** Aynı anahtarla yenilenen bildirimde (su kartı) süre baştan başlasın. */
  epoch = $state(0);
  #left = new Map<string, number>();
  #lastRun: string | null = null;

  glance = $state<AgentEvent | null>(null);
  #glanceTimer: ReturnType<typeof setTimeout> | undefined;
  #statuses = new Map<string, AgentStatus>();
  #nudgeTimer: ReturnType<typeof setTimeout> | undefined;
  #seen = new Set<string>();
  #reminded = new Set<string>();
  #lateSeen = new Set<string>();
  // Site izleme (F3): düşen site için renk alanı bir kez kırmızı.
  siteRed = $state(false);
  #siteTimer: ReturnType<typeof setTimeout> | undefined;
  // Pazartesi özeti: hafta değişimi dakikalık sayaçla fark edilir.
  #recapWeek = $derived(weekKey(new Date(data.minute)));

  constructor(s: IslandShell) {
    this.#s = s;
    $effect(() => onDue(due => this.#push(due.type === 'event' ? { id: `event:${due.due.key}`, src: due, hold: LONG_HOLD_MS } : { id: `${due.type}:${due.done.key}`, src: due, hold: LONG_HOLD_MS })));
    // Bildirim çentiği hapta kısılmış bellekle çizilmesin (1-P1-04).
    $effect(() => {
      const key = this.notice?.key;
      if (key && untrack(() => s.island.level) === 0 && inTauri) void call('island_prewarm');
    });
    $effect(() => {
      const id = this.ticking ? this.notice?.key : null;
      void this.epoch;
      if (!id) return;
      return untrack(() => {
        const left = this.leftOf(id);
        const start = performance.now();
        const timer = setTimeout(() => this.settle(id), left);
        void this.#checkAway();
        return () => {
          clearTimeout(timer);
          if (this.#left.has(id)) this.#left.set(id, Math.max(0, left - (performance.now() - start)));
        };
      });
    });
    // Küçültülen, öne alınan ve bakılan isteklerin kaydı kaynağı bitince silinir.
    $effect(() => {
      const ids = new Set(s.ctx.approvals.map(r => r.id));
      const waiting = new Set(this.entries.flatMap(e => (e.settled ? [] : [e.id])));
      untrack(() => {
        if ([...this.#small].some(id => !ids.has(id))) this.#small = new Set([...this.#small].filter(id => ids.has(id)));
        if (this.#first !== null && !ids.has(this.#first) && !waiting.has(this.#first)) this.#first = null;
      });
    });
    // Rahatsız etme açıkken bekleyen varsa kapanıp kapanmadığına ara ara bakılır; bekleyen yoksa sayaç yok.
    $effect(() => {
      if (!this.quiet || !inTauri || (!this.parked && !this.#smallAsks.length)) return;
      const timer = setInterval(() => void this.#askQuiet(false), QUIET_CHECK_MS);
      return () => clearInterval(timer);
    });
    // Rahatsız etme bitti: geç kalmış pil notu artık yanlış bilgi.
    $effect(() => {
      if (this.quiet) return () => (this.entries = dropWhere(this.entries, e => e.group === 'toast:battery'));
    });
    // Anlık not süresinde gösterilemediyse düşer; gösterilen artık bayatlamaz.
    $effect(() => {
      const stale = this.entries.filter(e => e.staleAt !== null);
      if (!stale.length) return;
      const shown = s.stage.card?.key;
      if (shown && stale.some(e => e.id === shown)) {
        untrack(() => (this.entries = this.entries.map(e => (e.id === shown ? { ...e, staleAt: null } : e))));
        return;
      }
      const at = Math.min(...stale.map(e => e.staleAt ?? Infinity));
      const timer = setTimeout(() => (this.entries = dropWhere(this.entries, e => e.staleAt !== null && e.staleAt <= Date.now())), Math.max(0, at - Date.now()) + 5);
      return () => clearTimeout(timer);
    });
    // Kartı (ya da açık adada kendisi) görülen istek: araca düşerse bir daha büyümez. Biten istekler listeden çıkar.
    $effect(() => {
      const asks = s.ctx.approvals;
      const key = s.stage.card?.key;
      const open = s.island.level > 0 && AI_TABS.has(s.tab);
      untrack(() => {
        const next = new Set<string>();
        for (const r of asks) {
          const keys = [approvalKey(r, false), approvalKey(r, true)];
          if (keys.some(k => this.#seenAsks.has(k)) || (r.actionable && (open || keys.includes(key ?? '')))) keys.forEach(k => next.add(k));
        }
        if (next.size !== this.#seenAsks.size || [...next].some(k => !this.#seenAsks.has(k))) this.#seenAsks = next;
      });
    });
    // Sonuç bekler kapatılınca bekleyenler de bırakılır (kapalı özellik bellek tutmaz). Karara bağlanan sonuç sıradan çıkar.
    $effect(() => {
      if (!s.features.resultHold && untrack(() => data.held.length)) data.held = [];
      const keys = new Set(data.held.map(h => h.key));
      untrack(() => (this.entries = dropWhere(this.entries, e => e.src.type === 'held' && !keys.has(e.src.held.key))));
    });
    // Engellenen işlemler görüldü: kartı ya da oturumun ayrıntısı açık. Kalmayınca kart da kapanır.
    $effect(() => {
      const shown = s.stage.card?.denied?.session ?? (s.island.level > 1 && s.tab === 'ai' ? data.watched : null);
      const agents = s.ctx.agents;
      untrack(() => {
        const all = new Set(agents.flatMap(a => (a.denied ?? []).map(d => d.id)));
        const fresh = (agents.find(a => a.id === shown)?.denied ?? []).filter(d => !this.#deniedSeen.has(d.id));
        if (fresh.length || [...this.#deniedSeen].some(id => !all.has(id))) this.#deniedSeen = new Set([...[...this.#deniedSeen].filter(id => all.has(id)), ...fresh.map(d => d.id)]);
        this.entries = dropWhere(this.entries, ({ src }) => src.type === 'toast' && Boolean(src.toast.denied) && !agents.find(a => a.id === src.toast.denied?.session)?.denied?.length);
      });
    });
    // Yeni bir onay isteği: ada kapalıysa çentik bildirimi görünür (adayı açmaz), açıksa AI bölümüne geçilir
    // (Kokpit'te Kokpit minisi, yalnız onayla; K3). Sesi Rust çalar (ayarlar ve "Rahatsız etme" orada denetlenir).
    $effect(() => {
      // Katlanan kartlar da sayılır: "göster" ile geri gelince yeniden ses çalmasın.
      const ids = [...s.ctx.approvals, ...s.ctx.folded].map(r => r.id);
      untrack(() => {
        const fresh = ids.some(id => !this.#seen.has(id));
        this.#seen = new Set(ids);
        if (!fresh) return;
        void this.#askQuiet();
        s.send({ type: 'attention', tab: s.cockpitHome ? 'cockpit' : undefined });
        void call('sound_play', { kind: 'attention' });
      });
    });
    // Kaynağı değişen kalıcı bildirim kalkar: dolan Zodymetre başka yerden (dock, widget, sohbet) yeniden başlatıldı,
    // sıfırlandı ya da silindi; plan silindi. Yoksa "bitti" kartı cevap bekler gibi süresiz dururdu.
    $effect(() => {
      const t = data.today;
      if (!t) return;
      const meters = new Set(t.meters.filter(m => m.endsAt === null && m.leftMs === 0).map(m => m.id));
      const plans = new Set(t.events.map(e => e.id));
      void this.entries;
      untrack(() => {
        if (data.timerDone?.meter && !meters.has(data.timerDone.meter.id)) data.timerDone = null;
        if (data.eventDue && !plans.has(data.eventDue.id)) data.eventDue = null;
        this.entries = dropWhere(this.entries, ({ src }) => (src.type === 'timer' ? Boolean(src.done.meter && !meters.has(src.done.meter.id)) : src.type === 'event' && !plans.has(src.due.id)));
      });
    });
    // AI modülü kapanınca oturumlardan gelenler bırakılır: açılacak oturum yok, bekleyen sonuç çentikte kalırdı.
    $effect(() => {
      if (data.settings.modules.agents) return;
      untrack(() => {
        if (data.held.length) data.held = [];
        this.entries = dropWhere(this.entries, ({ src }) => src.type === 'flash' || src.type === 'held' || src.type === 'reminder');
      });
    });
    // Windows bildirimleri kapatılınca ya da uygulamanın seçimi kalkınca sırada bekleyen metni de düşer.
    $effect(() => {
      const prefs = data.settings.winNotes;
      const messages = $state.snapshot(data.settings.messages);
      const apps = new Set(prefs?.on ? prefs.apps.map(a => a.id.toLowerCase()) : []);
      untrack(() => (this.entries = dropWhere(this.entries, ({ src }) => src.type === 'toast' && Boolean(src.toast.win && (src.toast.win.msg ? !allowed(src.toast, messages) : !apps.has(src.toast.win.aumid.toLowerCase()))))));
    });
    // Dolan zamanlayıcının bildirimi Zodymetre ya da Bugün, gelen planın bildirimi Ajanda görülünce kalkar.
    $effect(() => {
      if (s.island.level === 0) return;
      const tab = s.tab;
      void this.entries;
      const timers = tab === 'today' || tab === 'meters';
      if (timers && data.timerDone?.meter) data.timerDone = null;
      if (tab === 'agenda' && data.eventDue) data.eventDue = null;
      if (tab === 'modes') {
        if (data.modeDone) data.modeDone = null;
        if (data.timerDone?.focus) data.timerDone = null;
      }
      untrack(
        () =>
          (this.entries = dropWhere(this.entries, ({ src }) =>
            timers ? src.type === 'timer' && !src.done.focus : tab === 'agenda' ? src.type === 'event' : tab === 'modes' ? src.type === 'mode' || (src.type === 'timer' && Boolean(src.done.focus)) : false,
          )),
      );
    });
    // Bir ajan işini bitirdi ya da hata verdi: ses (ayar açıksa), ada kapalıysa kısa bildirim.
    $effect(() => {
      const agents = s.ctx.agents;
      void agents.map(a => a.status).join();
      untrack(() => this.#agentsChanged(agents));
    });
    // Bekleme hatırlatması (Özellikler → açıksa): yanıtını uzun süredir bekleyen oturum bir kez hatırlatılır.
    // Ayrı zamanlayıcı yok: ajan verisinin dakikalık hesabıyla (data.minute) birlikte bakılır. Uzun bekleyen
    // onay isteğinde başlık değişir (noticeFor); eşik aşıldığı an bir kez ses çalar.
    $effect(() => {
      const on = s.features.waitAlert;
      const minutes = s.features.waitAlertMin;
      const agents = s.ctx.agents;
      void data.minute;
      untrack(() => {
        if (!on) return;
        const seen = this.#watching();
        let rang = false;
        for (let due = dueReminder(agents, Date.now(), minutes, this.#reminded); due; due = dueReminder(agents, Date.now(), minutes, this.#reminded)) {
          this.#reminded.add(due.key);
          if (seen) continue;
          this.#push({ id: `remind:${due.key}`, src: { type: 'reminder', reminder: due }, hold: LONG_HOLD_MS });
          rang = true;
        }
        if (rang) void call('sound_play', { kind: 'attention' });
      });
    });
    $effect(() => {
      const key = this.notice?.key;
      if (!key?.endsWith(':late')) return;
      untrack(() => {
        if (this.#lateSeen.has(key)) return;
        this.#lateSeen.add(key);
        void call('sound_play', { kind: 'attention' });
      });
    });
    // Site izleme (Özellikler → Site izle, F3): yalnız özellik açıkken dinlenir. İkinci uyarıyı Rust engeller.
    $effect(() => {
      if (!s.features.siteWatch) return;
      const off = on<SiteDown>('sites://down', down => {
        this.siteRed = true;
        clearTimeout(this.#siteTimer);
        this.#siteTimer = setTimeout(() => (this.siteRed = false), SITE_RED_MS);
        this.show(siteNote(down), REMIND_MS);
      });
      return () => {
        off();
        clearTimeout(this.#siteTimer);
        this.siteRed = false;
      };
    });
    // Su ve mola modülü: ayrı zamanlayıcı yok; dakikalık sayaçla (data.minute) bakılır. Modül kapalıyken etki
    // hiçbir şeye bağlanmaz ve dosyaya/IPC'ye dokunmaz. Sayaç modül açıldığı andan başlar (ilk not hemen gelmez).
    $effect(() => {
      if (!s.features.water) return;
      const since = Date.now();
      // Sayı baştan bilinsin: yeniden açılıştan sonraki ilk "geri al" içilmiş bardak sanılmasın.
      untrack(() => void this.#waterToday(dayKey(new Date())));
      $effect(() => {
        void data.minute;
        untrack(() => void this.#maybeWater(since));
      });
      const off = on<number>('water://changed', glasses => {
        this.#waterCount(glasses);
        this.#drank(glasses);
      });
      return () => {
        off();
        this.entries = dropWhere(this.entries, e => e.src.type === 'toast' && e.src.toast.finish?.kind === 'water');
      };
    });
    // Pazartesi özeti (Özellikler → Pazartesi haftalık özet): haftanın ilk açılışında bir kez geçen hafta.
    $effect(() => {
      const week = this.#recapWeek;
      if (!s.features.usage || !s.features.weeklyRecap) return;
      untrack(() => void this.#showRecap(week));
    });
  }

  #agentsChanged(agents: IslandShell['ctx']['agents']) {
    const s = this.#s;
    const features = s.features;
    const before = this.#statuses;
    const events = agentEvents(this.#statuses, agents, Date.now());
    this.#statuses = new Map(agents.map(a => [a.id, a.status]));
    // Biten turlar günlük sayaca yazılır: sabah notunun "Dün" satırı (F4) ve Gün › Bugün özeti (G6) bunu okur.
    for (const e of events) if (e.kind === 'done') recordDone();
    if (events.some(e => e.kind === 'done')) this.#queueNudge();
    // L1: limit yenilenince kendiliğinden sürdürülen oturum (hatadan çalışmaya, "Kaldığı yerden devam ediyor").
    const resumed = agents.find(a => before.get(a.id) === 'error' && a.status === 'running' && a.resumed);
    if (resumed && !this.#watching()) this.show({ key: `resumed:${resumed.id}:${Date.now()}`, mood: 'done', title: RESUMED, detail: `${resumed.project}`, tab: 'ai' }, REMIND_MS);
    // Yanıtı verilen oturumun bekleyen hatırlatması artık yanlış bilgi.
    this.entries = dropWhere(this.entries, ({ src }) => src.type === 'reminder' && !agents.some(a => a.status === 'waiting_input' && `${a.id}:${a.statusSince}` === src.reminder.key));
    const sound = events.at(-1);
    // G5: sahnede/seçili olan oturumun kendi bitişi zaten görünüyor; yalnız diğerleri.
    const other = events.filter(e => e.session !== data.selected && e.session !== s.miniScene.lead).at(-1);
    const glanced = other && s.island.level > 0 && features.otherGlance ? other : null;
    if (glanced) this.#showGlance(glanced);
    if (sound) void call('sound_play', { kind: sound.kind });
    // Sonuç bekler (F2): dosya değiştiren bitiş kısa bildirim değil, Uygula/Vazgeç'e kadar bekleyen sonuç olur.
    for (const e of events) {
      if (!holdsResult(e, features.resultHold)) continue;
      data.held = pushHeld(data.held, e);
      const held = data.held.find(h => h.key === e.key);
      if (held) this.#push({ id: `held:${held.key}`, src: { type: 'held', held }, hold: LONG_HOLD_MS });
    }
    for (const e of events) {
      if (holdsResult(e, features.resultHold)) continue;
      // Ölçüm (Faz 7.2; yalnız tanı kaydı açıkken yazılır): Zodyvel'in olayı aldığı andan çentiğin çizildiği ana.
      const at = agents.find(a => a.id === e.session)?.turnEndedAt ?? undefined;
      // Ada açıkken AI ekranında ya da göz atmada zaten görüldüyse kart olmaz; başka ekrandaysa ada kapanınca gösterilir.
      const skip = !data.settings.island.flash ? 'kapali' : this.#watching() || e === glanced ? 'ada_acik' : null;
      if (skip) {
        void call('report_mark', { label: `cizim:${e.kind}:${skip}`, at });
        continue;
      }
      this.#push({ id: e.key, src: { type: 'flash', event: e }, hold: e.kind === 'error' ? LONG_HOLD_MS : HOLD_MS });
      requestAnimationFrame(() => void call('report_mark', { label: `cizim:${e.kind}`, at }));
    }
  }

  /** Ada açık ve AI ekranında: oturumun durumu zaten görünüyor. */
  #watching = () => this.#s.island.level > 0 && AI_TABS.has(this.#s.tab);

  /** Z8: biten iş bir eşiğe (1, 3, 5, 10…) denk geldiyse "Bitti" notu söndükten sonra bir moral notu. Sıklık
   * ve sessiz saat nudge.ts'te; tam ekran, sunum ve rahatsız etme Windows'a sorulur. Gösterilemezse hak yanmaz. */
  #queueNudge() {
    const features = this.#s.features;
    if (!features.nudges) return;
    let lastAt: number | null = null;
    try {
      lastAt = Number(localStorage.getItem(NUDGE_KEY)) || null;
    } catch {
      return;
    }
    const nudge = nudgeFor({ doneToday: doneToday(), now: new Date(), lastAt, everyMin: features.nudgeEveryMin });
    if (!nudge) return;
    clearTimeout(this.#nudgeTimer);
    this.#nudgeTimer = setTimeout(async () => {
      if (this.#taken || this.#s.island.level > 0 || !this.#s.features.nudges) return;
      if (await this.#still()) return;
      try {
        localStorage.setItem(NUDGE_KEY, String(Date.now()));
      } catch {
        return;
      }
      this.show(nudge, REMIND_MS);
    }, FLASH_MS + 500);
  }

  #waterBusy = false;

  /** Bugünün bilinen bardak sayısı: dosya günde bir okunur, sonrası `water://changed` ile gelir. */
  #waterSeen: { day: string; n: number } | null = null;
  /** Son bardaktan önceki WATER_KEY; bardak geri alınınca hatırlatma saati de geri döner. */
  #waterBefore: number | null = null;

  async #waterToday(day: string): Promise<number | undefined> {
    if (this.#waterSeen?.day === day) return this.#waterSeen.n;
    const n = inTauri ? await call<number>('water_get', { day }) : 0;
    // Okurken bir bardak sayıldıysa olaydaki sayı daha yenidir.
    if (n !== undefined && this.#waterSeen?.day !== day) this.#waterSeen = { day, n };
    return this.#waterSeen?.day === day ? this.#waterSeen.n : undefined;
  }

  /** Bardak nereden sayılırsa sayılsın (ada, widget, Dock) hatırlatma saati baştan başlar. */
  #waterCount(n: number) {
    const day = dayKey(new Date());
    const was = this.#waterSeen?.day === day ? this.#waterSeen.n : 0;
    this.#waterSeen = { day, n };
    if (n > was) {
      this.#waterBefore = stored(WATER_KEY);
      keep(WATER_KEY, Date.now());
      keep(WATER_LATER_KEY, null);
    } else if (n < was && this.#waterBefore !== null) {
      keep(WATER_KEY, this.#waterBefore);
      this.#waterBefore = null;
    }
  }

  /** Su hatırlatması: saati uygunsa, geride kalındıysa, ada kapalı, başka bildirim yok ve Windows rahatsız edilmeyi
   * istemiyorsa gösterilir. Gösterilemezse hak yanmaz (bir sonraki dakika yeniden bakılır). */
  async #maybeWater(since: number) {
    const s = this.#s;
    if (this.#waterBusy || this.#taken || s.island.level > 0) return;
    const now = new Date();
    const { waterEveryMin: everyMin, waterGoal: goal, waterFrom: from, waterTo: to } = s.features;
    if (!waterDue({ now, lastAt: stored(WATER_KEY), since, nudgeAt: stored(NUDGE_KEY), laterAt: stored(WATER_LATER_KEY), everyMin, from, to })) return;
    this.#waterBusy = true;
    try {
      const day = dayKey(now);
      const known = await this.#waterToday(day);
      if (known === undefined || waterBehind(now, known, goal, from, to) < 1 || (await this.#still())) return;
      const glasses = (await this.#waterToday(day)) ?? known;
      if (this.#taken || s.island.level > 0 || !s.features.water || waterBehind(now, glasses, goal, from, to) < 1) return;
      if (!keep(WATER_KEY, now.getTime())) return;
      keep(WATER_LATER_KEY, null);
      this.show(waterToast(now, glasses, goal, from, to), WATER_SHOW_MS);
    } finally {
      this.#waterBusy = false;
    }
  }

  /** Su kartı düğmeleri: "İçtim" bardağı sayar (kart dolan bardağı gösterip kapanır), "Geri al" onu siler,
   *  "15 dk sonra" kapatır ve yeniden sorar. */
  waterAction = async (action: 'drink' | 'later' | 'undo') => {
    const { t, fin } = this.#waterCard();
    if (!t || !fin || fin.drank !== (action === 'undo')) return;
    if (action === 'undo') {
      this.settle(t.key);
      if (inTauri) await call<number>('water_log', { day: dayKey(new Date()), delta: -1 });
      return;
    }
    if (action === 'later') {
      keep(WATER_LATER_KEY, Date.now() + WATER_LATER_MS);
      return this.settle(t.key);
    }
    const glasses = inTauri ? await call<number>('water_log', { day: dayKey(new Date()), delta: 1 }) : fin.glasses + 1;
    if (glasses !== undefined && this.#waterCard().t?.key === t.key) this.#drank(glasses, true);
  };

  #waterCard() {
    const entry = this.entries.find(e => e.src.type === 'toast' && e.src.toast.finish?.kind === 'water');
    const t = entry?.src.type === 'toast' ? entry.src.toast : null;
    return { t, fin: t?.finish?.kind === 'water' ? t.finish : null };
  }

  /** Bardak sayıldı: karttan (`asked`) ya da başka yerden (dock, widget, Karşılama; sayı arttıysa). Görünen kart teşekkür
   *  edip kapanır, daha gösterilmemiş hatırlatma düşer. */
  #drank(glasses: number, asked = false) {
    const { t, fin } = this.#waterCard();
    if (!t || !fin || fin.drank || (!asked && glasses <= fin.glasses)) return;
    if (this.#s.stage.card?.key !== t.key) return this.close(t.key);
    // Anahtar aynı kalır: çentik yeniden açılmaz, yalnız bardak dolar ve yazı değişir.
    const toast: Toast = { ...t, mood: 'done', title: drankLine(glasses, fin.goal), detail: waterDetail(glasses, fin.goal), finish: { ...fin, glasses, drank: true } };
    this.#push({ id: t.key, src: { type: 'toast', toast }, hold: WATER_DONE_MS });
  }

  /** Rahatsız etme açık mı. `hide`: cevap gelene kadar yeni bildirim bekletilir. */
  async #askQuiet(hide = true) {
    if (!inTauri) return;
    const turn = ++this.#askTurn;
    if (hide) this.#asking = true;
    const on = await call<boolean>('sound_quiet').catch(() => false);
    if (turn !== this.#askTurn) return;
    this.quiet = on === true;
    this.#checked = new Set([...this.#s.ctx.approvals, ...this.#s.ctx.folded].map(r => r.id));
    this.#asking = false;
  }

  /** Kartın süresi başlarken bir kez sorulur; masada kimse yoksa süre dönüşte kaldığı yerden sayılır. */
  async #checkAway() {
    if (!inTauri || this.#awayBusy) return;
    this.#awayBusy = true;
    if ((await call<boolean>('input_away')) === true) {
      this.away = true;
      await call('input_back');
      this.away = false;
    }
    this.#awayBusy = false;
  }

  /** Dürtme ve su notu için: Windows şu an rahatsız edilmeyi istemiyor (tam ekran, sunum ya da Rahatsız etme). */
  async #still(): Promise<boolean> {
    return inTauri && ((await call<boolean>('system_quiet')) === true || (await call<boolean>('sound_quiet')) === true);
  }

  /** Karttaki "Küçült": istek cevaplanmadan hapa iner. */
  shrink = () => {
    const r = this.#s.stage.request;
    if (!r?.actionable) return;
    this.#small = new Set([...this.#small, r.id]);
    if (this.#first === r.id) this.#first = null;
  };

  /** Küçük bekleyen istek yeniden kart olur (Rahatsız etme açıkken de: kullanıcı kendisi istedi). */
  grow = (id: string) => {
    this.#small = new Set([...this.#small].filter(x => x !== id));
    this.#first = id;
  };

  /** Kapalı adadaki "1 işlem engellendi" işaretine basıldı: listeli kart (kullanıcı istedi, hemen çıkar). */
  openDenied = (session: string) => {
    const a = this.#s.ctx.agents.find(x => x.id === session);
    if (!a?.denied?.length) return;
    const { more: _, ...toast } = this.#deniedNotice(a);
    this.#push({ id: toast.key, src: { type: 'toast', toast }, hold: LONG_HOLD_MS, front: true });
  };

  /** Listeden "Öne al". */
  front = (id: string) => (this.#first = id);

  /** "Sıradakileri geç": bekleyenler gösterilmeden biter; cevap bekleyen onaylar kalır, kalıcılar çentiğe oturur. */
  skip = () => {
    for (const t of this.#line.rest) if (t.kind === 'entry') this.settle(t.entry.id);
  };

  #push(next: Incoming) {
    if (!passes(next)) void this.#askQuiet();
    if (this.entries.some(e => e.id === next.id)) {
      this.#left.delete(next.id);
      this.epoch++;
    }
    this.entries = enqueue(this.entries, next, this.#s.stage.card?.key ?? null);
  }

  /** Bildirimin kalan süresi; araya başka bildirim girdiyse geri gelince en az RESUME_MS. */
  leftOf(id: string): number {
    const saved = this.#left.get(id);
    const left = saved === undefined ? (this.hold ?? HOLD_MS) : this.#lastRun === id ? saved : Math.max(RESUME_MS, saved);
    this.#left.set(id, left);
    this.#lastRun = id;
    return left;
  }

  /** Gösterim bitti: kısa bildirim gider, kalıcı olan çentiğe oturur, araçta bekleyen onay Zody gözlerine döner. */
  settle = (id: string) => {
    this.#left.delete(id);
    if (this.#first === id) this.#first = null;
    const ask = this.#s.ctx.approvals.find(r => id === approvalKey(r, false) || id === approvalKey(r, true));
    if (ask) {
      if (!ask.actionable) this.#seenAsks = new Set([...this.#seenAsks, approvalKey(ask, false), approvalKey(ask, true)]);
      return;
    }
    this.entries = settleEntry(this.entries, id);
  };

  /** Karara bağlandı (Bitiş düğmeleri): kalıcı olsa da sıradan çıkar. */
  close = (id: string) => {
    this.#left.delete(id);
    this.entries = dropWhere(this.entries, e => e.id === id);
  };

  /** Kısa not; `ms` ekranda kalma süresi. Sırası gelince gösterilir (`quick`: hemen, gösterilemezse düşer). */
  show = (toast: Toast, ms: number) => {
    if (this.#s.onlyAi && !toast.quick && !AI_TABS.has(toast.tab)) return;
    this.#push({ id: toast.key, src: { type: 'toast', toast }, hold: ms, ...(toast.quick && { front: true, staleAt: Date.now() + INSTANT_STALE_MS }) });
  };

  /** Seçilen uygulamadan gelen Windows bildirimi (win-notes.svelte.ts). "Yalnız AI bildirimleri" açıkken çıkmaz: işlem
   *  merkezinde zaten duruyor. */
  winNote = (n: WinNote) => {
    if (this.#s.onlyAi) return;
    if (n.msg) return this.#push(messageEntry(this.entries, n, n.msg));
    const toast: Toast = { key: `win:${n.id}`, mood: 'idle', title: n.title, detail: n.body, tab: 'pc', win: { id: n.id, app: n.app, aumid: n.aumid } };
    this.#push({ id: toast.key, src: { type: 'toast', toast }, group: `win:${n.aumid.toLowerCase()}` });
  };

  #showGlance(e: AgentEvent) {
    this.glance = e;
    clearTimeout(this.#glanceTimer);
    this.#glanceTimer = setTimeout(() => (this.glance = null), GLANCE_MS);
  }

  closeGlance = () => {
    this.glance = null;
    clearTimeout(this.#glanceTimer);
  };

  // Arka planda başlatılan görev hatayla bitti: ada açıksa yazma sahnesi gösterir, kapalıysa çentik notu.
  taskFailed = (fail: TaskFailed) => {
    if (this.#watching()) return;
    const title = fail.taskNo ? `${fail.taskNo}. görev başlamadı` : 'Görev başlamadı';
    this.show({ key: `task:${fail.sessionId}`, mood: 'error', title, detail: fail.message, tab: 'ai' }, REMIND_MS);
  };

  // Zody'nin bir işi bitti (J1): ada kapalıysa çentikte kısa, sıcak bir not.
  jobEnded = (ended: JobsChanged['ended']) => {
    if (!ended || (this.#s.island.level > 0 && this.#s.tab === 'zody')) return;
    const note = endedNote(ended);
    this.show({ key: `job:${ended.id}`, mood: note.mood, title: note.title, detail: note.detail, tab: 'ai' }, REMIND_MS);
  };

  // J5: Defter'den "Projeye ekle" geldi; onay kartı Zody sohbetinde. Ada açıksa oraya geçer, kapalıysa çentik notu
  // (tıklayınca Zody açılır). Kendi kendine ada açılmaz: kullanıcı başka pencerede çalışıyor olabilir.
  mergeAsked = () => {
    if (this.#s.island.level > 0) return void this.#s.pick('zody');
    this.show({ key: `merge-ask:${Date.now()}`, mood: 'attention', title: 'Fork eklemek için onayın lazım', detail: 'Kart Zody sohbetinde seni bekliyor', tab: 'zody' }, REMIND_MS);
  };

  // N1: nöbet yeni fork buldu; soru Zody sohbetinde. Ada açıksa oraya geçer, kapalıysa çentik notu. İlk bakışın
  // tanıma notu çentiğe çıkmaz (yalnız sohbette).
  watchFound = (f: WatchFound) => {
    const { notice } = watchText(f);
    if (!notice) return;
    if (this.#s.island.level > 0) return void this.#s.pick('zody');
    this.show({ key: `watch-found:${Date.now()}`, mood: 'attention', title: notice, detail: 'Zody sohbetinde', tab: 'zody' }, REMIND_MS);
  };

  // Pil notu (Özellikler → Pil bildirimleri): şarja takıldı/çıkarıldı, pil azaldı. Ada açıksa gösterilmez.
  batteryChanged = (before: Battery | null, after: Battery | null) => {
    const note = data.settings.features.batteryAlerts ? batteryNote(before, after, Date.now()) : null;
    if (!note) return;
    // "Pil azaldı" ada açıkken de sıraya girer; takıldı/çıkarıldı notu o an görülmezse anlamsızdır.
    const low = note.mood === 'attention' || note.mood === 'error';
    if (!low && this.#s.island.level > 0) return;
    this.show(note, low ? REMIND_MS : 4000);
  };

  async #showRecap(week: string) {
    let shown: string | null = null;
    try {
      shown = localStorage.getItem(RECAP_KEY);
    } catch {
      return; // Depo yoksa her açılışta göstermektense hiç göstermez.
    }
    if (shown === week) return;
    await loadUsage();
    // Ada o an açıksa bu hafta için bir sonraki açılışa kalır.
    if (this.#s.island.level > 0) return;
    try {
      localStorage.setItem(RECAP_KEY, week);
    } catch {
      return;
    }
    const note = data.usage ? weeklyNote(data.usage.summary, data.usage.spans) : null;
    if (note) this.show(note, REMIND_MS);
  }

  /** Onaya/terminale git kısayollarının kısa notu. */
  note = (title: string, detail: string) => {
    this.show({ key: `jump:${Date.now()}`, mood: 'idle', title, detail, tab: 'ai', quick: true }, TOAST_MS);
  };

  // Sustur kısayolu / tepsi: kısa "Sesler kapalı/açık" notu.
  soundToggled = (on: boolean) => {
    const key = data.settings.shortcuts.mute;
    const title = on ? 'Sesler açık' : 'Sesler kapalı';
    const detail = key ? `${key} ile değiştir` : 'Tepsiden değiştir';
    this.show({ key: `sound:${Date.now()}`, mood: on ? 'idle' : 'sleep', title, detail, tab: this.#s.ctx.hoverTab, quick: true }, TOAST_MS);
  };

  /** Çember menüden istem seçildi; hangisi olduğu gelmez. */
  promptCopied = () => {
    this.show({ key: `prompt:${Date.now()}`, mood: 'done', title: 'İstem kopyalandı', detail: 'Panoda, yapıştırabilirsin', tab: 'ai', quick: true }, TOAST_MS);
  };

  // Uzaktan Kontrol yalnız açıldığı oturum için geçerlidir: yeniden açılışta Deneysel anahtarı kapanır, çentikte kısa not.
  async remoteStartupNote() {
    if (!inTauri || !(await call<boolean>('remote_startup_note'))) return;
    this.show({ key: `remote-off:${Date.now()}`, mood: 'idle', title: "Erişim Orta'ya indi", detail: 'Uzaktan Kontrol kapandı', tab: this.#s.ctx.hoverTab }, 4000);
  }

  // Güncelleme sonrası ilk açılışta "0.x.y'ye güncellendi" notu (bir kez); sürüm ayarlara kaydedilir. Kış davetinin sorulup
  // sorulmayacağı da burada belli olur (lib/winter.ts).
  async checkUpdated() {
    if (!inTauri) return;
    try {
      const current = await getVersion();
      const previous = data.settings.island.lastSeenVersion;
      const ask = winterNext(data.settings.island.winterAsk, previous, data.settings.appearance);
      if (previous === current && ask === data.settings.island.winterAsk) return;
      const note = updateNote(previous, current, Date.now());
      const next = structuredClone($state.snapshot(data.settings));
      next.island.lastSeenVersion = current;
      next.island.winterAsk = ask;
      await saveSettings(next);
      if (note) this.show(note, REMIND_MS);
    } catch {
      // Sürüm okunamazsa not gösterilmez.
    }
  }
}
