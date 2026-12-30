// İmleç (Island kabuğunun parçası, DERIN 4.4): Rust'tan ve DOM'dan gelen fare olayları, çentikteki haplar
// (ara boy / mini pencere), adadan çıkışta kapanma, dosya rafı sürüklemesi ve dinlenme.
import { untrack } from 'svelte';
import { call, inTauri, on } from '../../lib/ipc';
import { leaveDelay } from '../../lib/island-machine';
import { MINI_CLOSE_MS, MINI_IDLE_MS, miniFor, peekable, targetKey, type NotchTarget } from '../../lib/live';
import { data } from '../../lib/store.svelte';
import { chatHolds } from '../../lib/chat.svelte';
import type { Attachment } from '../../lib/write';
import type { ShelfDrag } from '../../lib/types';
import type { Tab } from '../../lib/tabs';
import type { IslandShell } from './shell.svelte';

// Dosya rafı: bırakınca kısa bir not kalır; fare adaya girmezse ada kapanır.
const DROP_STAY_MS = 1800;
// Fare ada üzerinde uzun süre kıpırdamazsa sürekli animasyonlar duraklar; ilk harekette devam eder.
const REST_MS = 12_000;

export class Cursor {
  #s: IslandShell;
  pointerInside = false;
  #leaveTimer: ReturnType<typeof setTimeout> | undefined;
  // Pencere bölgesi ada şeklinde olduğu için fare olayları yalnız ada üzerindeyken gelir.
  // Şeritte kısa bekleme (sekmelere giderken yanlışlıkla açılmasın) sonra mini.
  #hoverTimer: ReturnType<typeof setTimeout> | undefined;
  /** İmleç kapalı adanın şeridinde (DOM girişi ya da Rust'un "stripEnter" bildirimiyle); ikisi bir kez sayılır. */
  stripHover = false;
  // Mini pencerenin kapanma sayacı ayrıdır: adadan çıkışta hoverTimer temizlenir, bu temizlenmemeli.
  #miniTimer: ReturnType<typeof setTimeout> | undefined;
  /** Bekleme süresi dolunca açılacak hap (çıkış olayı yanlış geldiyse beklemeyi sürdürmek için). */
  #notchPending: NotchTarget | null = null;
  /** "Kapat"la kapatılan mini pencere fare çentikten çıkana kadar yeniden açılmaz. */
  miniShut: string | null = null;
  #lastMove = Date.now();
  resting = $state(false);
  #restTimer: ReturnType<typeof setTimeout> | undefined;
  dropped = $state<number | null>(null);
  #droppedTimer: ReturnType<typeof setTimeout> | undefined;

  constructor(s: IslandShell) {
    this.#s = s;
    // Güvenlik ağı: çentikten çıkış olayı bazen ulaşmaz (pencere dışına hızlı çıkış). Açık mini pencerede ve ara boyda fare
    // MINI_IDLE_MS boyunca hiç oynamadıysa (pencere dışındaki fare olay üretmez) hap hâline döner.
    $effect(() => {
      if (!s.notch.peekKey) return;
      this.#lastMove = Date.now();
      let timer: ReturnType<typeof setTimeout>;
      let stopped = false;
      const check = () => {
        const left = MINI_IDLE_MS - (Date.now() - this.#lastMove);
        if (left <= 0) {
          // İmleç hâlâ adanın üstünde kıpırdamadan duruyorsa (en üst satırda WebView2 olay almayabilir) açık kalır.
          if (inTauri) {
            void call<boolean>('island_pointer_inside')
              .catch(() => false)
              .then(inside => {
                if (stopped) return;
                if (inside) {
                  this.#lastMove = Date.now();
                  timer = setTimeout(check, MINI_IDLE_MS);
                } else untrack(this.leaveNotch);
              });
            return;
          }
          return void untrack(this.leaveNotch);
        }
        timer = setTimeout(check, left);
      };
      timer = setTimeout(check, MINI_IDLE_MS);
      const move = () => (this.#lastMove = Date.now());
      window.addEventListener('pointermove', move, { passive: true });
      return () => {
        stopped = true;
        clearTimeout(timer);
        window.removeEventListener('pointermove', move);
      };
    });
    // Dosyayı çentiğe bırak (F5): oturumun adına bırakılan dosya yazma sahnesine yalnız yoluyla eklenir; o
    // oturum seçili açılır, Enter'a basılmaz (kullanıcı gönderir). Yalnız özellik açıkken dinlenir.
    $effect(() => {
      if (!s.features.fileDrop) return;
      return on<{ session: string; items: Attachment[] }>('shelf://write', drop => {
        if (!drop.items.length) return;
        clearTimeout(this.#leaveTimer);
        data.writeAttach = drop.items;
        s.router.write(drop.session);
      });
    });
    $effect(() => {
      // Ada açıldı: şerit girişi tüketildi; kapanınca bir sonraki giriş yeniden sayılır.
      if (s.island.level > 0) this.stripHover = false;
    });
    // Ekran değişince (kısayolla açılış, sekme, sahne) dinlenme biter: duraklatılmış giriş animasyonu içeriği
    // görünmez bırakmasın (G4 kademesi 'both' dolgusuyla başlar). Hapta da geçerli (4-D2): yeni bildirim ve
    // ajan durumu değişimi sayacı baştan başlatır.
    $effect(() => {
      void s.notices.notice?.key;
      void s.ctx.agents.map(a => a.status).join();
      void s.island.level;
      void s.island.tab;
      void s.island.write;
      void s.island.search;
      untrack(() => {
        this.resting = false;
        this.#restLater();
      });
    });
  }

  // Fare çentikteki bir hapa geldi: onay/soru ve boştaki Zody ilgili bölümü açar; süren etkinlik ve bitti
  // gibi bilgi olayları ara boyda genişler (ayara göre doğrudan da açılabilir).
  notchHover = (target: NotchTarget | null) => {
    const n = this.#s.notch;
    clearTimeout(this.#hoverTimer);
    clearTimeout(this.#miniTimer);
    const pending = this.#notchPending;
    this.#notchPending = null;
    if (target === null) {
      this.miniShut = null;
      // Hap açılmayı beklerken gelen "çıktı" olayı da doğrulanır; imleç hâlâ hapın üstündeyse açılış sürer.
      if (!n.peekKey && pending && inTauri) {
        void call<boolean>('island_pointer_inside')
          .catch(() => false)
          .then(inside => {
            if (inside && !n.peekKey && this.#s.island.level === 0) this.notchHover(pending);
          });
        return;
      }
      // Açık hap (ara boy/mini) yalnız imleç gerçekten adanın alanından çıkınca kapanır. Ekranın en üst
      // satırından girilince WebView2 ve şerit penceresi (shelf/catcher.rs) imleç hâlâ hapın içindeyken
      // "çıktı" olayı üretebiliyor: kapatmadan önce Rust'a imlecin gerçek yeri sorulur.
      if (n.peekKey && inTauri) return this.#leaveNotchWhenOut(n.miniKind && !this.#s.reduce ? MINI_CLOSE_MS : 0);
      // Mini pencere fare kısa bir an dışarı kaçınca titremesin: MINI_CLOSE_MS bekleyip hap hâline döner.
      if (n.miniKind && !this.#s.reduce) return void (this.#miniTimer = setTimeout(this.leaveNotch, MINI_CLOSE_MS));
      return this.leaveNotch();
    }
    const key = targetKey(target);
    if (n.peekKey === key || this.#s.island.level > 0) return;
    if (this.miniShut === key) return;
    if (data.settings.island.reveal === 'click' || n.prefs.hover === 'click') return;
    // Küçültülmüş onay ve engellenen işlemler tıklayınca kart olur; üstünden geçmek adayı açmaz.
    if (target === 'notice' && (n.view.notice?.finish || ((n.view.notice?.small || n.view.notice?.denied) && !n.plain))) return;
    const delay = data.settings.island.hoverDelayMs;
    const widen = n.prefs.hover === 'peek' || n.prefs.hover === 'mini';
    if (miniFor(target, n.prefs, n.view.notice) || (widen && peekable(target, n.view.notice))) {
      // Bir hap zaten açıksa diğerine geçiş beklemeden olur.
      if (n.peekKey) n.peekKey = key;
      else {
        this.#notchPending = target;
        this.#hoverTimer = setTimeout(() => {
          this.#notchPending = null;
          n.peekKey = key;
        }, delay);
      }
      return;
    }
    if (this.#s.dock) return;
    this.#notchPending = target;
    this.#hoverTimer = setTimeout(() => {
      this.#notchPending = null;
      if (typeof target === 'string') this.#s.router.openNotch(target);
      else this.#s.router.openItem(target);
    }, delay);
  };

  /** Fare hapın içindeki mikrofon/kamera noktasında: yalnız kartı açar, hapın kendi açılışını bekletmez, iptal eder. */
  privacyHover = (inside: boolean) => {
    const n = this.#s.notch;
    clearTimeout(this.#hoverTimer);
    this.#notchPending = null;
    if (!inside) return void (n.privacyOpen = false);
    this.#hoverTimer = setTimeout(() => (n.privacyOpen = true), data.settings.island.hoverDelayMs);
  };

  /** İmleç adanın alanındaysa 150 ms'de bir yeniden bakar (yalnız hap açıkken); çıkınca hap hâline döner.
   * Hapa yeniden gelinince notchHover bu sayacı temizler. */
  #leaveNotchWhenOut(wait: number) {
    const n = this.#s.notch;
    this.#miniTimer = setTimeout(async () => {
      if (!n.peekKey) return;
      if (await call<boolean>('island_pointer_inside').catch(() => false)) {
        if (n.peekKey) this.#leaveNotchWhenOut(150);
        return;
      }
      if (n.peekKey) this.leaveNotch();
    }, wait);
  }

  leaveNotch = () => {
    this.#s.notch.peekKey = null;
  };

  #scheduleLeave() {
    const s = this.#s;
    clearTimeout(this.#leaveTimer);
    // Raftan dışarı sürüklerken imleç adadan çıkar; sürükleme bitene dek ada açık kalır. Zody'ye yazarken
    // (ya da cevap beklerken) de kapanmaz: imleç kayınca yazı yarıda kalmasın; Esc ya da dışarı tıklama kapatır.
    const leaving = () => !this.pointerInside && !data.shelfOut && !(s.tab === 'zody' && chatHolds());
    this.#leaveTimer = setTimeout(async () => {
      if (!leaving()) return;
      // Ada büyürken imleç henüz küçük olan öğeden çıkıp büyüyen alanda durursa "girdi" olayı gelmez:
      // kapatmadan önce imlecin gerçek yeri sorulur. Hâlâ adadaysa yeniden bakılır (ilk kıpırtıda
      // onmousemove içeri sayar ve bu bekleme biter).
      if (inTauri && s.island.level > 0 && (await call<boolean>('island_pointer_inside'))) {
        if (leaving()) this.#scheduleLeave();
        return;
      }
      if (leaving()) s.send({ type: 'leave' });
    }, leaveDelay(s.compact ? 2 : s.island.level));
  }

  // Dosya rafı: adaya dosya sürüklenince raf açılır (OLE sürüklemesi sürerken fare olayı gelmez, adayı
  // bu olay açar). Bırakınca kısa bir not kalır; fare adaya girmezse ada kapanır. Vazgeçilirse hemen kapanır.
  shelfDragged = (drag: ShelfDrag) => {
    const s = this.#s;
    clearTimeout(this.#leaveTimer);
    clearTimeout(this.#hoverTimer);
    this.#notchPending = null;
    this.pointerInside = false;
    if (drag.kind === 'enter') {
      s.greeter.cancel();
      s.send({ type: 'tab', tab: 'shelf' });
    } else if (drag.kind === 'send') {
      // Bir AI oturumunun adına bırakıldı: sonucun notu (shelf://sent) okunsun diye ada biraz açık kalır.
      this.#leaveTimer = setTimeout(() => {
        if (!this.pointerInside) s.send({ type: 'leave' });
      }, DROP_STAY_MS + 1200);
    } else if (drag.kind === 'drop') {
      this.dropped = drag.count;
      clearTimeout(this.#droppedTimer);
      this.#droppedTimer = setTimeout(() => (this.dropped = null), DROP_STAY_MS + 1200);
      this.#leaveTimer = setTimeout(() => {
        if (!this.pointerInside) s.send({ type: 'leave' });
      }, DROP_STAY_MS);
    } else if (s.island.tab === 'shelf') {
      s.send({ type: 'leave' });
    }
  };

  shelfOutDone = () => {
    this.pointerInside = false;
    this.#scheduleLeave();
  };

  /** `tab`: hover açılışında gidilecek sekme (hapın solundaki Zody Dots: 'ai'); yoksa olayın/hapın sekmesi. */
  pointer = (kind: string, tab?: Tab) => {
    const s = this.#s;
    if (kind === 'hover') {
      this.pointerInside = true;
      s.send({ type: 'hover', tab: s.home(tab ?? s.notch.view.notice?.tab ?? s.notch.view.lead?.tab ?? s.openTab) });
    } else if (kind === 'enter') {
      this.pointerInside = true;
      clearTimeout(this.#leaveTimer);
    } else if (kind === 'leave') {
      this.pointerInside = false;
      this.#scheduleLeave();
    } else if (kind === 'outside') {
      s.greeter.cancel();
      s.send({ type: 'outside' });
    } else if (kind === 'escape') {
      s.greeter.cancel();
      s.send({ type: 'escape' });
    } else if (kind === 'stripEnter') {
      // Rust'taki bırakma penceresi şeride girişi gördü (en üst satırda WebView2 fare olayı almayabilir).
      if (s.island.level === 0 && !this.stripHover) this.onmouseenter();
    } else if (kind === 'stripLeave') {
      if (s.island.level === 0 && this.stripHover) this.onmouseleave();
    }
  };

  onmouseenter = () => {
    const s = this.#s;
    if (s.island.level === 0) {
      if (this.stripHover) return;
      this.stripHover = true;
      // Hapta dinlenirken WebView2 önbelleklerini bırakmış olabilir: bekleme süresinde geri istenir.
      void call('island_prewarm');
      clearTimeout(this.#hoverTimer);
      // Bildirim kartı üstüne gelince ada açılmaz: kart bekler, düğmelerine basılabilsin (tıklayınca açılır).
      if (s.stage.on || s.winter.on) return;
      // Dock'taki ada yalnız Zody'ye tıklayınca açılır; ekrandaki hap ya da gösterge üstüne gelinince ada açmaz.
      if (s.dock) return;
      const delay = data.settings.island.hoverDelayMs;
      if (s.greeter.enter(delay, s.notch.on, s.notch.urgentOn)) return;
      // Tıklama kipinde yalnız tıklamayla açılır (çentiğe ya da Zody'ye).
      if (data.settings.island.reveal === 'click') return;
      // Çentikte hap varsa fareyi haplar karşılar (notchHover); Bitiş zaten büyük ve düğmeli.
      if (s.notch.on) return;
      this.#hoverTimer = setTimeout(() => this.pointer('hover'), delay);
    } else {
      this.pointer('enter');
    }
  };

  onmouseleave = () => {
    this.stripHover = false;
    this.#s.stage.leave();
    this.#s.notch.privacyOpen = false;
    this.notchHover(null);
    clearTimeout(this.#hoverTimer);
    this.#s.greeter.cancel();
    this.pointer('leave');
  };

  onmousemove = () => {
    // Sürükle-bırak sonrası tarayıcı "girdi" olayını atlayabilir: fare adada kımıldıyorsa içeride sayılır.
    if (!this.pointerInside && this.#s.island.level > 0) this.pointer('enter');
    if (this.resting) this.resting = false;
    this.#restLater();
  };

  /** Fare REST_MS boyunca kıpırdamadı: animasyonlar dinlenir. "Çıktı" olayı ulaşmadıysa (pencere dışına hızlı çıkış)
   *  ada, selam ya da üstünde sanılan hap açık kalmasın diye imlecin gerçek yeri bir kez sorulur. */
  #restLater() {
    clearTimeout(this.#restTimer);
    this.#restTimer = setTimeout(async () => {
      this.resting = true;
      const inside = () => (this.#s.island.level > 0 ? this.pointerInside : this.stripHover);
      if (!inTauri || !inside()) return;
      if ((await call<boolean>('island_pointer_inside')) === false && inside() && this.resting) this.onmouseleave();
    }, REST_MS);
  }
}
