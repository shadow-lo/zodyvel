// Yönlendirici (Island kabuğunun parçası, DERIN 4.4): tıklama, kısayol ve mini pencere düğmelerinin hangi
// ekranı açacağı; yazma sahnesi, kaynaklar, Medya alt sayfası, Zodymetre/Bitiş düğmeleri.
import { untrack } from 'svelte';
import { call } from '../../lib/ipc';
import type { FinishAction, Notice as NoticeData, AgentEvent } from '../../lib/notice';
import type { LiveItem, NotchTarget } from '../../lib/live';
import { openMessages, openWinNote } from '../../lib/win-notes.svelte';
import { answerApproval, answerQuestions, data, focusSession, musicControl, musicFocus, retryDenied, sendNote, sendTask, todayApply, unfoldApprovals } from '../../lib/store.svelte';
import { approvalJump, terminalTarget } from '../../lib/jump';
import { MAX_METERS } from '../../lib/today';
import { resting } from '../../lib/write';
import { git, loadGit, localGitOn } from '../../lib/localgit.svelte';
import { hub, hubOn } from '../../lib/sources.svelte';
import type { SourceId } from '../../lib/sources';
import { entryOf, locate, nextGroup, visibleGroups, type Sub } from '../../lib/groups';
import { bar, barReach, barSource } from '../bar';
import { listProfiles, useProfile } from '../../profiles/link';
import { compactTab } from '../../lib/sade';
import { isTab } from '../../lib/tabs';
import { barItems, currentItem, nextItem } from '../../lib/tabbar';
import { pinsOn, type ApprovalRequest, type ShelfItem } from '../../lib/types';
import type { MiniAction } from '../parts/NotchMini.svelte';
import type { IslandShell } from './shell.svelte';

// Minide düğme olmayan her yere (kartların arasındaki siyah boşluk, Zody, düz metin) tıklamak
// ayrıntıyı açar; ortadaki karta denk getirmek gerekmez. Simge çubuğu kendi kuralına bakar.
const NO_OPEN = 'button, a, input, textarea, select, label, summary, [role="button"], [contenteditable], nav, .items';

export class Router {
  #s: IslandShell;
  // Sağ kenar uygulama şeridi: kısayol varsa her açık ekranda (yazma sahnesi ve Uygulamalar sayfası hariç).
  barApps = $derived(pinsOn(data.settings.modules) ? (data.settings.apps ?? []) : []);
  // Raftan "AI aracına sor" (Yeni görünüm + Özellikler → Raftan AI aracına sor): sahne o dosya ekli açılır.
  askOn = $derived.by(() => this.#s.writeOn && this.#s.features.shelf && this.#s.features.shelfAsk);
  // Onaya git / Terminale git kısayolları (Yeni görünüm + Özellikler → Onaya ve terminale git).
  jumpOn = $derived.by(() => this.#s.features.jumpKeys && data.settings.modules.agents);

  constructor(s: IslandShell) {
    this.#s = s;
    $effect(() => {
      if ((s.island.level < 2 || s.island.tab !== 'ai') && untrack(() => hub.detail)) hub.detail = null;
    });
    // Yerel Git: GitHub kutucuğunun sayısı için açılışta (ya da özellik açılınca) depolara bir kez bakılır.
    // Sonrası yalnız istenince (Depolarım, Yenile, commit); yoklama yok.
    $effect(() => {
      if (localGitOn() && hubOn() && untrack(() => !git.overview && !git.loading && !git.error)) void loadGit();
    });
  }

  /** Kokpit minisindeki onay kartından ayrıntı (dosya farkı, soruyu cevapla, planı oku): o oturumun AI ayrıntısı. */
  approvalDetail = () => {
    const first = this.#s.ctx.approvals[0];
    if (first) this.miniAction({ op: 'detail', session: first.sessionId });
    else this.#s.open();
  };

  onminiclick = (event: MouseEvent) => {
    const island = this.#s.island;
    if (island.level !== 1 || island.write || island.search || island.profiles || event.button !== 0) return;
    if ((event.target as Element).closest(NO_OPEN) || window.getSelection()?.toString()) return;
    // AI modülü kapalıyken Karşılama Ekranı boşluğu boş bir AI ayrıntısı açmasın.
    if (island.tab === 'ai' && !data.settings.modules.agents) return;
    this.#s.open();
  };

  /** ✎: yazma sahnesi; `target` verilirse o oturum (ya da yeni görev) seçili açılır. */
  write = (target: string | 'new' | null = null) => {
    if (!this.#s.writeOn) return;
    data.writeTarget = target;
    this.#s.send({ type: 'write' });
  };

  // Kaynaklar düzeni: ızgaradan Mail/GitHub ayrıntısı; geri dönünce mini Kaynaklar.
  openSource = (id: SourceId) => {
    if (id === 'mail') return this.openMail();
    if (this.#s.compact) return this.#s.pick('github');
    hub.detail = id;
    this.#s.open();
  };
  closeSource = () => this.#s.send({ type: 'shrink' });

  // Üst çubuktan alt sayfa (Faz 3, lib/groups.ts). AI Oturumlar ve GitHub ayrıntıda açılır.
  goSub = (sub: Sub) => {
    const s = this.#s;
    if (sub === 'write') return this.write();
    // Sade: GitHub da kendi ekranı; AI ayrıntısı yok.
    if (s.compact) return s.pick(sub === 'home' ? 'ai' : sub);
    if (sub === 'home') {
      // Z5: ilk açılan alan (AI minisi). Sabit ekrandan AI'ya geçiş zaten miniye iner; AI ayrıntısından küçülür.
      hub.detail = null;
      s.pick('ai');
      return s.send({ type: 'shrink' });
    }
    if (sub === 'music') {
      hub.detail = null;
      return s.pick('music');
    }
    if (sub === 'github') {
      hub.detail = 'github';
      s.pick('ai');
      return s.open();
    }
    hub.detail = null;
    s.pick(sub);
    // Sekmeler › Karşılama Ekranı: AI simgesi karşılamayı açar (ayrıntıdaysa küçülür); ayrıntı karşılamaya tıklayınca.
    if (sub === 'ai') s.send({ type: s.welcome ? 'shrink' : 'open' });
  };

  // Z5 sekme döngüsü: üst çubukta tekerlek, ← → (ada odaktayken) ya da "Sekmeler arası geç" kısayolu. Yazma ve
  // arama sahnesinde çubuk yok, döngü de yok. Grubun girişi tıklamadakiyle aynı (son açılan alt sayfa).
  cycle = (dir: 1 | -1) => {
    const s = this.#s;
    const { level, tab, write, search, profiles } = s.island;
    if (level === 0 || write || search || profiles) return;
    const reach = barReach(s.ctx.tabs, s.writeOn);
    if (s.compact) {
      const item = nextItem([...s.sade.bar, 'more'], s.sade.bar.includes(tab) ? tab : 'more', dir);
      if (!item) return;
      bar.dir = dir;
      return s.pick(item);
    }
    if (s.flat) {
      // T2 Sekmeler: gruplar yok, simgeler sırayla.
      const cur = currentItem(tab, barSource(tab));
      const item = nextItem(barItems(data.settings.modules.order, s.ctx.tabs, reach.github), cur, dir);
      if (!item || item === cur) return;
      bar.dir = dir;
      return this.goSub(item);
    }
    const here = locate(tab, barSource(tab), reach.layout, level === 1);
    const next = nextGroup(visibleGroups(reach).map(g => g.id), here.group, dir);
    const sub = next && entryOf(next, reach, bar.last[next] ?? null);
    if (!sub || sub === here.sub) return;
    bar.dir = dir;
    this.goSub(sub);
  };

  // Saat ekranındaki Mail kartı ve Kaynaklar'daki Mail çipi: Mail sekmesi (Faz 5b).
  openMail = () => this.#s.pick('mail');

  ask = (item: ShelfItem) => {
    data.writeAttach = [{ path: item.path, name: item.name, dir: item.dir }];
    this.write();
  };

  // Bildirime tıklama: ilgili bölüm açılır. Biten bir oturumun bildirimi o oturumu seçer; yazıda dosya
  // sayısı varsa doğrudan ayrıntıya, o oturumun Değişenler sekmesine gidilir.
  #openNotice(n: NoticeData) {
    if (n.open) {
      data.selected = n.open.session;
      data.usageOpen = false;
      data.detailTab = n.open.section;
    }
    this.#s.pick(n.open?.section ? n.tab : this.#s.home(n.tab));
    if (n.open?.section) this.#s.open();
  }

  // Çentiğe tıklama: olay varsa onun bölümü; süren etkinlikte ilgili sekme (AI: o oturumun ayrıntısı).
  openNotch = (target: NotchTarget = 'notice') => {
    const notch = this.#s.notch;
    notch.peekKey = null;
    if (target === 'idle') return this.#s.cursor.pointer('hover');
    if (target === 'ai') return this.#s.cursor.pointer('hover', 'ai');
    // Gözler: öndeki hapın (müzik) ya da son hareketin sekmesi değil, olağan açılış sekmesi ("Son bıraktığım" seçiliyse o).
    if (target === 'home') {
      const s = this.#s;
      const last = data.settings.island.hover === 'last' && s.ctx.tabs.includes(s.island.tab) ? s.island.tab : null;
      const home = s.ctx.hoverTab !== 'music' ? s.ctx.hoverTab : (s.ctx.tabs.find(t => t !== 'music') ?? 'music');
      return s.cursor.pointer('hover', last ?? home);
    }
    if (target === 'notice') {
      const n = this.#s.stage.card ?? notch.view.notice;
      if (!n) return;
      // Küçültülmüş onay: hapına basınca kartı geri gelir (minimal çentikte kart yok, ada açılır).
      if (n.small && !notch.plain) return this.#s.notices.grow(n.small.id);
      // Engellenen işlemler: işarete basınca listeli kart açılır; kartın kendisine basınca o oturumun ayrıntısı.
      if (n.denied && !this.#s.stage.card && !notch.plain) return this.#s.notices.openDenied(n.denied.session);
      // Bakılan bildirim sıradan çıkar (kalıcı olan çentikte kalır, onay cevap bekler).
      this.#s.notices.settle(n.key);
      if (n.denied) return this.#openSession(n.denied.session);
      // Windows bildirimi adayı değil kendi uygulamasını açar.
      if (n.win?.msg) return void openMessages(n.win.msg);
      if (n.win) return void openWinNote(n.win.id);
      return this.#openNotice(n);
    }
    this.openItem(target);
  };

  /** Bir oturumun AI ayrıntısı (Kokpit, Gelenler, göz atma, mini pencere). */
  #openSession(session: string) {
    data.selected = session;
    data.usageOpen = false;
    data.detailTab = null;
    this.#s.pick('ai');
    this.#s.open();
  }

  // Mini pencerelerin düğmeleri (NotchMini): mevcut AI, medya ve Zodymetre işlemleri.
  miniAction = (action: MiniAction): void => {
    const notch = this.#s.notch;
    switch (action.op) {
      case 'stop':
        return void call('task_stop', { session: action.session });
      case 'front':
        return void focusSession(action.session);
      case 'detail':
        notch.peekKey = null;
        return this.#openSession(action.session);
      case 'write':
        if (!this.#s.writeOn) return this.miniAction({ op: 'detail', session: action.session });
        notch.peekKey = null;
        return this.write(action.session);
      case 'close': {
        // Süren etkinlik hap hâline döner.
        this.#s.cursor.miniShut = notch.peekKey;
        notch.peekKey = null;
        return;
      }
      case 'music':
        return void musicControl(action.action);
      case 'musicFocus':
        notch.peekKey = null;
        return void musicFocus();
      case 'timer': {
        const id = action.id;
        const op = action.action;
        if (op === 'reset') notch.peekKey = null;
        return void todayApply(
          op === 'add' ? { op: 'timerAdd', id, minutes: 5 } : { op: op === 'start' ? 'timerStart' : op === 'pause' ? 'timerPause' : 'timerReset', id },
        );
      }
    }
  };

  // Süren etkinliğin sekmesi: AI → o oturumun ayrıntısı, müzik → müzik, Zodymetre → Bugün.
  openItem = (item: LiveItem) => {
    this.#s.notch.peekKey = null;
    if (item.session) {
      data.selected = item.session;
      data.usageOpen = false;
      data.detailTab = null;
    }
    this.#s.pick(item.tab);
    if (item.kind === 'working') this.#s.open();
  };

  // Ara boydaki Zodymetre düğmeleri ve Bitiş bildirimi.
  timerAction = (op: 'start' | 'pause' | 'add', item: LiveItem) => {
    if (item.kind === 'mode') {
      void todayApply(op === 'add' ? { op: 'modeAdd', minutes: 5 } : { op: op === 'start' ? 'modeResume' : 'modePause' });
      return;
    }
    const id = item.meterId;
    void todayApply(op === 'add' ? { op: 'timerAdd', id, minutes: 5 } : { op: op === 'start' ? 'timerStart' : 'timerPause', id });
  };

  finishAction = (action: FinishAction) => {
    const card = this.#s.stage.card ?? this.#s.notch.view.notice;
    const fin = card?.finish;
    if (!card || !fin) return;
    if (fin?.kind === 'water') return void this.#s.notices.waterAction(action === 'drink' || action === 'undo' ? action : 'later');
    if (fin?.kind === 'result') {
      // Uygula da Vazgeç de yalnız bildirimi kapatır; Zodyvel dosyalara dokunmaz (geri alma ayrı karar).
      const key = fin.held.key;
      data.held = data.held.filter(h => h.key !== key);
      this.#s.notch.peekKey = null;
      return;
    }
    if (fin?.kind === 'mode') {
      if (action === 'reopen') void todayApply({ op: 'modeReopen' });
      else if (action === 'break') void this.#startBreak();
      if (`mode:${data.modeDone?.key}` === card.key) data.modeDone = null;
      this.#s.notices.close(card.key);
      return;
    }
    const id = fin?.kind === 'meter' ? (fin.meterId ?? undefined) : undefined;
    if (action === 'add') void todayApply({ op: 'timerAdd', id, minutes: 5 });
    else if (action === 'again') void todayApply({ op: 'timerStart', id });
    if (`timer:${data.timerDone?.key}` === card.key) data.timerDone = null;
    this.#s.notices.close(card.key);
  };

  /** Karttaki Onayla/Reddet: ada açılmadan cevap. Hata metni kartta görünür, istek yerinde kalır. */
  answerCard = (id: string, decision: 'allow' | 'deny') => answerApproval(id, decision);

  /** Karttaki seçenek: tek sorunun cevabı doğrudan araca gider. */
  answerQuestion = (r: ApprovalRequest, value: string) => answerQuestions(r.id, { [r.questions[0]?.question ?? '']: value });

  /** Karttan oturuma yazı: çalışıyorsa tur biterken iletilen not, boştaysa yeni görev. Kart gönderilince kapanır. */
  canWrite = (session: string | undefined): boolean => {
    const a = session && this.#s.features.agentNotes ? this.#s.ctx.agents.find(x => x.id === session) : undefined;
    return a !== undefined && (resting(a) ? a.canTask : a.status === 'running' && a.canNote);
  };
  /** Engellenenler kartı › "Yeniden denesin". */
  retryDenied = async (session: string, id: number): Promise<string | null> => {
    const a = this.#s.ctx.agents.find(x => x.id === session);
    return a ? retryDenied(a, id) : 'Bu oturum kapanmış.';
  };
  writeCard = async (session: string, text: string): Promise<string | null> => {
    const a = this.#s.ctx.agents.find(x => x.id === session);
    if (!a) return 'Bu oturum kapanmış.';
    const key = this.#s.stage.card?.key;
    const error = resting(a) ? await sendTask(a, text) : await sendNote(a, text, false);
    if (error) return error;
    if (this.#s.stage.card?.key === key) this.#s.stage.mode = 'card';
    if (key) this.#s.notices.settle(key);
    return null;
  };

  // Mod Bitişi › "Mola ver · 5 dk": "Mola" adlı Zodymetre (yoksa ve yer varsa eklenir) 5 dakikayla başlar.
  async #startBreak() {
    const find = () => data.today?.meters.find(m => m.name === 'Mola');
    if (!find()) {
      if ((data.today?.meters.length ?? 0) >= MAX_METERS) {
        const title = 'Mola için yer yok';
        this.#s.notices.show({ key: `break:${Date.now()}`, mood: 'attention', title, detail: `En çok ${MAX_METERS} Zodymetre olur`, tab: 'meters' }, 4000);
        return;
      }
      const error = await todayApply({ op: 'meterAdd', name: 'Mola', minutes: 5, color: '#4fcf86', sound: true });
      if (error) return;
    }
    const meter = find();
    if (!meter) return;
    await todayApply({ op: 'timerSet', id: meter.id, minutes: 5 });
    await todayApply({ op: 'timerStart', id: meter.id });
  }

  openGlance = (e: AgentEvent) => {
    this.#s.notices.closeGlance();
    this.#openSession(e.session);
  };

  #goApproval() {
    const s = this.#s;
    const jump = approvalJump(s.ctx.approvals, s.ctx.folded);
    if (!jump) return s.notices.note('Bekleyen onay yok', 'Bir istek gelince bu kısayol onu açar');
    // Katlanan kart "göster" gibi geri açılır; istenen istek öne alınır.
    if (jump.unfold) unfoldApprovals();
    data.approvalFirst = jump.id;
    if (s.cockpitHome) s.send(s.island.level === 0 ? { type: 'hover', tab: 'cockpit' } : { type: 'attention', tab: 'cockpit' });
    else s.send({ type: 'tab', tab: 'ai' });
  }

  async #goTerminal() {
    const s = this.#s;
    const target = terminalTarget(s.ctx.agents, [...s.ctx.approvals, ...s.ctx.folded], data.selected);
    if (!target) return s.notices.note('Öne getirilecek pencere yok', 'Penceresi bilinen açık oturum bulunamadı');
    const error = await focusSession(target.id);
    if (error) s.notices.note(`${target.project}: pencere açılamadı`, error);
  }

  /** Profil şeridi. Liste önce gelir: ada açılırken boyu bir kez hesaplanır. Açıkken kısayol seçimi ilerletir. */
  async #openStrip() {
    const s = this.#s;
    if (s.island.profiles) return s.stripNext?.();
    const now = await listProfiles();
    if (!now || !s.visible) return;
    s.strip = now;
    s.send({ type: 'profiles' });
  }

  /** Şeritten seçim: önce ada kapanır, görünüm sonra değişir. */
  pickProfile = (id: number) => {
    const s = this.#s;
    const same = id === s.strip?.active;
    s.send({ type: 'outside' });
    if (!same) useProfile(id).catch(e => s.notices.note('Profil değişmedi', String(e)));
  };

  shortcut = (action: string, id: string | null) => {
    const s = this.#s;
    if (action === 'toggle') {
      if (s.visible) s.send({ type: 'toggle', tab: s.openTab });
    } else if (action === 'tab' || action === 'tabBack') {
      // Rust bu kısayolu yalnız ada açıkken kaydeder; diğer zamanlarda tuşlar uygulamalara gider.
      if (s.visible) this.cycle(action === 'tab' ? 1 : -1);
    } else if (action === 'openTab') {
      // Masaüstü widget'ına tıklandı (Rust widgets_open): yalnız açık modülün sekmesi.
      if (id === 'github') {
        // Başlat menüsündeki Değişiklikler karosu: GitHub ayrıntısı.
        if (s.visible && hubOn() && data.settings.features.sourceGithub) this.goSub('github');
        return;
      }
      const want = s.compact && isTab(id) ? compactTab(id) : id;
      const tab = s.ctx.tabs.find(t => t === want);
      if (s.visible && tab) s.send({ type: 'tab', tab: s.home(tab) });
    } else if (action === 'session') {
      // Çember menüde seçilen, terminali bulunamayan oturum: Rust gizli adayı da gösterir (island.rs `show_session`).
      if (s.ctx.agents.some(a => a.id === id)) this.#openSession(id!);
    } else if (action === 'search') {
      if (s.visible && s.searchOn) s.send({ type: 'search' });
    } else if (action === 'profiles') {
      if (s.visible) void this.#openStrip();
    } else if (action === 'dockSearch') {
      // Dock'taki arama tuşu: gizli ada (tam ekran uygulama) da açılır, Rust pencereyi gösterir (island.rs `summon`).
      if (s.searchOn) s.send({ type: 'search' });
    } else if (action === 'write') {
      if (s.visible) this.write();
    } else if (action === 'approval') {
      if (s.visible && this.jumpOn) this.#goApproval();
    } else if (action === 'terminal') {
      // Ada gizliyken de çalışır (tam ekran uygulamadan terminale dönmek için).
      if (this.jumpOn) void this.#goTerminal();
    } else if ((action === 'approve' || action === 'deny') && id && id === data.keyTarget) {
      data.keyDecision = { id, decision: action === 'approve' ? 'allow' : 'deny' };
      // Ekranda onu alacak kart yoksa karar bekletilmez: sonra açılan kart görülmeden onaylanmasın.
      setTimeout(() => {
        if (data.keyDecision?.id === id) data.keyDecision = null;
      }, 0);
    }
  };
}
