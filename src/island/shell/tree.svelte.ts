// 25 ve 26 Aralık'ın Noel ağacı (Island kabuğunun parçası): ne zaman çıkacağı ve neyin onu durduracağı. Açılıştan,
// gece yarısından ve uykudan dönüşten bir dakika sonra çıkar. Gün, zaten dakikada bir ilerleyen data.minute ile izlenir;
// bu iki gün dışında ve ağaç gösterildikten sonra zamanlayıcı da sorgu da yok.
import { untrack } from 'svelte';
import { isoDay } from '../../lib/agenda';
import { call, inTauri } from '../../lib/ipc';
import { data, saveSettings } from '../../lib/store.svelte';
import { TREE_WAIT_MS, treeDue, treeMs } from '../../lib/tree';
import { quiet } from './calm';
import type { IslandShell } from './shell.svelte';
import { CLOSE_MS } from './stage-times';

export class TreeShow {
  #s: IslandShell;
  /** Ayarlar yüklendi. */
  #ready = $state(false);
  /** Bu oturumda gösterilen gün: ayar yazılamasa da ikinci kez çıkmaz. */
  #shown = $state('');
  /** Açılıştan ya da günün başlamasından beri bir dakika geçti. */
  #ripe = $state(false);
  /** Windows'a soruluyor: kısa süre, yeni kart araya girmesin. */
  #asking = $state(false);
  /** Ada ağaçtan çentiğe toplanıyor: sıradaki kart bundan sonra çıkar. */
  #closing = $state(false);
  #was = false;
  #busy = false;

  due = $derived.by(() => {
    void data.minute;
    return this.#dueNow();
  });
  /** Bunlar ağaçtan önce gelir. Diğer bildirimler ağacı bekler. */
  blocked = $derived.by(() => {
    const { notch, ctx } = this.#s;
    return ctx.approvals.length > 0 || notch.osdOn || notch.chargeOn || notch.remoteOn;
  });
  /** Ağaca yer var mı. */
  #room = $derived.by(() => {
    const s = this.#s;
    return s.visible && !s.dock && s.island.level === 0 && !this.blocked;
  });
  #free = $derived.by(() => {
    const s = this.#s;
    return this.#ready && this.#room && data.settings.island.welcomed && s.greeter.greeting === null && !s.stage.on && !s.winter.first;
  });
  /** Ağaç ekranda. */
  on = $derived.by(() => this.#s.greeter.greeting === 'tree' && this.#room);
  /** Bildirim sahnesi bekler. */
  holds = $derived.by(() => this.#asking || this.#closing || this.#s.greeter.greeting === 'tree');

  constructor(s: IslandShell) {
    this.#s = s;
    $effect(() => {
      if (!this.#ready || !this.due) return;
      const timer = setTimeout(() => (this.#ripe = true), TREE_WAIT_MS);
      return () => {
        clearTimeout(timer);
        this.#ripe = false;
      };
    });
    // Sessizlik sürüyorsa bir sonraki dakikada yeniden sorulur.
    $effect(() => {
      if (!this.#ripe || !this.due || !this.#free) return;
      void data.minute;
      untrack(() => void this.#try());
    });
    // Onay, ses göstergesi, tam ekran, açılan ada: ağaç hemen biter.
    $effect(() => {
      if (s.greeter.greeting === 'tree' && !this.#room) untrack(() => s.greeter.endTree());
    });
    $effect(() => {
      const on = this.on;
      untrack(() => {
        const ended = this.#was && !on;
        this.#was = on;
        // Önemli bir şey böldüyse beklenmez.
        if (!ended || s.reduce || !this.#room) return;
        this.#closing = true;
        setTimeout(() => (this.#closing = false), CLOSE_MS + 20);
      });
    });
  }

  /** Saate o an bakar: uzun bir bekleyişten (uyku) sonra data.minute daha ilerlememiş olabilir. */
  #dueNow(): boolean {
    const today = isoDay(new Date());
    return this.#shown !== today && treeDue({ on: data.settings.island.tree, treeDay: data.settings.island.treeDay, today });
  }

  start(): void {
    this.#ready = true;
    // Tarayıcı önizlemesinde ağaç yalnız adres #agac ile, tarihten bağımsız çıkar.
    if (inTauri) return;
    this.#shown = isoDay(new Date());
    if (location.hash.includes('agac')) this.preview();
  }

  /** Ayarlar › Ada › "Şimdi göster": güne ve sessizliğe bakmaz, "gösterildi" yazmaz. */
  preview = () => {
    if (this.#free && !this.#busy) this.#show();
  };

  async #try() {
    if (this.#busy) return;
    this.#busy = true;
    this.#asking = true;
    try {
      if (await quiet()) return;
      if ((await call<boolean>('input_away')) === true) {
        // Masada kimse yok: döndükten bir dakika sonra çıkar. Beklerken bildirimler tutulmaz.
        this.#asking = false;
        await call('input_back');
        await new Promise(resolve => setTimeout(resolve, TREE_WAIT_MS));
        this.#asking = true;
        if (await quiet()) return;
      }
      if (!this.#dueNow() || !this.#free) return;
      const day = isoDay(new Date());
      this.#shown = day;
      this.#show();
      const next = structuredClone($state.snapshot(data.settings));
      next.island.treeDay = day;
      void saveSettings(next);
    } finally {
      this.#busy = false;
      this.#asking = false;
    }
  }

  #show() {
    // Uzun süre hapta duran pencerenin belleği kısılmış olabilir.
    void call('island_prewarm');
    this.#s.greeter.tree(treeMs(this.#s.motion !== 'full'));
  }
}
