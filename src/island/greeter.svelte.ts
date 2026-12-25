// Peek ve karşılamanın durumu ile zamanlayıcıları. Island.svelte yalnız şunları çağırır: üzerine gelince
// `enter`, ayrılınca/dışarı tıklanınca `cancel`, boyut için `size`, açılışta `start`. Kararlar lib/peek.ts'de.
// Maskottan bağımsız: çizim parts/Peek.svelte ve parts/Welcome.svelte, maskot mascot/index.ts'den gelir.

import { inTauri } from '../lib/ipc';
import { HELLO_MS, HELLO_WIDE, OOBE_SIZE, PEEK, peekPlan, SETUP_LIST, startupGreeting, WAKE_ASK, WAKE_HI, WAKE_HI_MS, type Greeting } from '../lib/peek';
import { data, saveSettings } from '../lib/store.svelte';
import { themeOf } from '../lib/theme';
import { TREE_SIZE } from '../lib/tree';
import { WINTER_SIZE } from '../lib/winter';
import { MINI, type Size } from './levels';

export class Greeter {
  /** Şeritten kafasını çıkarmış maskot; `wave`: el sallıyor. */
  peek = $state<{ wave: boolean; key: number } | null>(null);
  /** Açılış selamı ya da tanıtım turu. */
  greeting = $state<Greeting | null>(null);
  /** Açılış selamının yanındaki tek bilgi (K2; Island hesaplar): varsa selam hapı genişler. */
  info = $state<string | null>(null);
  /** Hangi tur: kurulum listesi (Kokpit, Sekmeler, Piksel) ya da Zody/Saat'in üç adımlı turu. Açılırkenki temaya göre. */
  tourKind = $state<'list' | 'classic'>('classic');
  /** Uyanış "Merhaba!"dan "Kurulum için tıkla"ya geçti (K5). */
  wakeAsk = $state(false);

  #open: () => void;
  #ready = false;
  #lastWaveAt: number | null = null;
  #hoverTimer: ReturnType<typeof setTimeout> | undefined;
  #holdTimer: ReturnType<typeof setTimeout> | undefined;
  #helloTimer: ReturnType<typeof setTimeout> | undefined;
  #wakeTimer: ReturnType<typeof setTimeout> | undefined;
  #treeTimer: ReturnType<typeof setTimeout> | undefined;

  /** `open`: mini açılır (Island'da `pointer('hover')`). */
  constructor(open: () => void) {
    this.#open = open;
  }

  /** Ayarlar yüklendikten sonra bir kez: ilk açılışta tur (Kokpit'te uyanış), sonra kısa selam. */
  start(): void {
    // Tarayıcı önizlemesinde ayarlar kaydedilmez; tur yalnız adres #karsilama ile, selam #selam ile görünür.
    // #uyanis: Kokpit temasında uyanış ve kurulum listesi.
    if (!inTauri) {
      const hash = location.hash;
      const wake = hash.includes('uyanis');
      if (wake) data.settings.appearance.layout = 'cockpit';
      data.settings.island.welcomed = !hash.includes('karsilama') && !wake;
      if (!hash.includes('selam') && !hash.includes('karsilama') && !wake) data.settings.island.greet = false;
    }
    this.#ready = true;
    const greeting = startupGreeting(data.settings.island, this.#cockpit());
    if (greeting === 'hello') this.#hello();
    else if (greeting === 'wake') this.#wake();
    else if (greeting === 'oobe') this.greeting = 'oobe';
    else if (greeting === 'tour') this.#tour();
  }

  /** Ayarlardan "Turu yeniden göster" (welcomed=false geldi): tur doğrudan açılır (uyanış yalnız ilk açılışta). */
  sync(welcomed: boolean): void {
    if (this.#ready && !welcomed && this.greeting !== 'tour' && this.greeting !== 'wake' && this.greeting !== 'oobe') {
      this.cancel();
      this.#endHello();
      this.endTree();
      this.winter(false);
      if (this.#cockpit()) this.#tour();
      else this.greeting = 'oobe';
    }
  }

  /** Noel ağacı: `ms` sonra kendi kapanır. Ne zaman çıkacağına shell/tree.svelte.ts karar verir. */
  tree(ms: number): void {
    this.cancel();
    this.greeting = 'tree';
    clearTimeout(this.#treeTimer);
    this.#treeTimer = setTimeout(() => this.endTree(), ms);
  }

  /** Süre doldu, ağaca tıklandı ya da önemli bir şey geldi. */
  endTree(): void {
    clearTimeout(this.#treeTimer);
    if (this.greeting === 'tree') this.greeting = null;
  }

  /** Kış daveti açılır ya da biter. Kararı shell/winter.svelte.ts verir. */
  winter(on: boolean): void {
    if (on) {
      this.cancel();
      this.greeting = 'winter';
    } else if (this.greeting === 'winter') this.greeting = null;
  }

  /** Uyanış hapına tıklandı ya da göz atmada "Kuruluma devam et": tur (Kokpit'te kurulum listesi) açılır. */
  beginTour(): void {
    clearTimeout(this.#wakeTimer);
    this.cancel();
    this.#tour();
  }

  /**
   * Şeride gelindi (ada kapalı). true: peek ya da tur bu girişi üstlendi; false: Island her zamanki gibi
   * gecikmeden sonra mini açar (tıklama kipinde açmaz).
   */
  enter(hoverDelayMs: number, notice: boolean, urgent = notice): boolean {
    // Tur ve uyanış girişi üstlenir: uyanışta mini açılmaz, kullanıcı tıklayınca tur gelir. Uyanışı yalnız
    // gerçek bir bildirim (onay, bitti, OSD, uzaktan kontrol) bölebilir; boş Zody hapı ya da müzik bölmez.
    if (this.greeting === 'tour' || ((this.greeting === 'wake' || this.greeting === 'oobe' || this.greeting === 'tree' || this.greeting === 'winter') && !urgent)) return true;
    const island = data.settings.island;
    const click = island.reveal === 'click';
    if (this.greeting === 'hello') {
      // Selam sürerken gelindi: maskot zaten dışarıda, kısa bekleyip mini (tıklama kipinde tıklanınca).
      this.#endHello();
      this.peek = { wave: false, key: Date.now() };
      if (!click) this.#hold(PEEK_HELLO_HOLD_MS);
      return true;
    }
    const plan = peekPlan({
      enabled: island.peek,
      click,
      reduceMotion: island.reduceMotion,
      notice,
      lastWaveAt: this.#lastWaveAt,
      now: Date.now(),
    });
    if (!plan.peek) return false;
    clearTimeout(this.#hoverTimer);
    this.#hoverTimer = setTimeout(() => {
      if (plan.wave) this.#lastWaveAt = Date.now();
      this.peek = { wave: plan.wave, key: Date.now() };
      if (plan.holdMs !== null) this.#hold(plan.holdMs);
    }, hoverDelayMs);
    return true;
  }

  /** Peek'e tıklandı: beklemeden mini. */
  click(): void {
    this.#endHello();
    this.#finish();
  }

  /** Fare ayrıldı, dışarı tıklandı ya da ada başka yoldan açıldı: maskot geri saklanır. */
  cancel(): void {
    clearTimeout(this.#hoverTimer);
    clearTimeout(this.#holdTimer);
    this.peek = null;
  }

  /** Selam, uyanış ve tur bitince (greeting null) çözülür: prewarm bunu bekler, zamanlayıcıyla yoklamaz. */
  settled(): Promise<void> {
    return new Promise(resolve => {
      const stop = $effect.root(() => {
        $effect(() => {
          if (this.greeting !== null) return;
          resolve();
          queueMicrotask(() => stop());
        });
      });
    });
  }

  finishTour(): void {
    this.greeting = null;
    if (!data.settings.island.welcomed) {
      const next = structuredClone($state.snapshot(data.settings));
      next.island.welcomed = true;
      void saveSettings(next);
    }
  }

  /** Peek, selam ya da tur sırasında adanın boyu; null: Island kendi boyunu kullanır. `dock`: ada Dock'ta, selam ve
   *  kafa uzatma çizilmez (Zody zaten Dock'ta görünür); uyanış ve tur kalır. */
  size(level: number, notice: boolean, urgent = notice, dock = false): Size | null {
    if (this.greeting === 'tour') return this.tourKind === 'list' ? SETUP_LIST : MINI;
    // Uyanış çentiğin canlı hapının (boş gözler, müzik, çalışan ajan) önüne geçer; gerçek bildirim önde kalır.
    if (this.greeting === 'oobe') return level > 0 || urgent ? null : OOBE_SIZE;
    if (this.greeting === 'tree') return level > 0 || urgent || dock ? null : TREE_SIZE;
    if (this.greeting === 'winter') return level > 0 || urgent ? null : WINTER_SIZE;
    if (this.greeting === 'wake') return level > 0 || urgent ? null : this.wakeAsk ? WAKE_ASK : WAKE_HI;
    if (level > 0 || notice || dock) return null;
    if (this.greeting === 'hello' && !this.peek) return this.info ? HELLO_WIDE : PEEK;
    return this.peek || this.greeting === 'hello' ? PEEK : null;
  }

  #hold(ms: number) {
    clearTimeout(this.#holdTimer);
    this.#holdTimer = setTimeout(() => this.#finish(), ms);
  }

  #finish() {
    this.cancel();
    this.#open();
  }

  #hello() {
    this.greeting = 'hello';
    this.#lastWaveAt = Date.now();
    this.#helloTimer = setTimeout(() => this.#endHello(), HELLO_MS);
  }

  #endHello() {
    clearTimeout(this.#helloTimer);
    if (this.greeting === 'hello') this.greeting = null;
  }

  #cockpit(): boolean {
    return themeOf(data.settings.appearance.layout).tour === 'cockpit';
  }

  #tour() {
    this.tourKind = themeOf(data.settings.appearance.layout).tour === 'classic' ? 'classic' : 'list';
    this.greeting = 'tour';
  }

  /** Kokpit uyanışı (K5): "Merhaba!" bir kez, sonra davet; hareket azaltılmışsa doğrudan davet. */
  #wake() {
    this.greeting = 'wake';
    this.wakeAsk = data.settings.island.reduceMotion;
    clearTimeout(this.#wakeTimer);
    if (!this.wakeAsk) this.#wakeTimer = setTimeout(() => (this.wakeAsk = true), WAKE_HI_MS);
  }
}

/** Açılış selamı sürerken üzerine gelinirse mini bu kadar sonra açılır. */
const PEEK_HELLO_HOLD_MS = 200;
