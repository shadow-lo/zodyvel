// Kış daveti (Island kabuğunun parçası): ne zaman çıkacağı ve cevabın ne yapacağı. Onay, ses göstergesi, tam ekran ya da
// açılan ada daveti yalnız örter; iş bitince geri gelir. Sorulduktan sonra zamanlayıcı da sorgu da yok.
import { untrack } from 'svelte';
import { call, inTauri } from '../../lib/ipc';
import { data, saveSettings } from '../../lib/store.svelte';
import { WINTER_BYE_MS, WINTER_IDLE_MS, WINTER_REST_MS, WINTER_WAIT_MS, winterDue } from '../../lib/winter';
import { quiet } from './calm';
import type { IslandShell } from './shell.svelte';
import { CLOSE_MS } from './stage-times';

export class WinterShow {
  #s: IslandShell;
  /** Sürüm kaydı okundu (notice.svelte.ts checkUpdated). */
  #ready = $state(false);
  /** Bu oturumda bitti: ayar yazılamasa da ikinci kez çıkmaz. */
  #over = $state(false);
  #ripe = $state(false);
  /** Windows'a soruluyor: yeni kart araya girmesin. */
  #asking = $state(false);
  /** Ada davetten çentiğe toplanıyor. */
  #closing = $state(false);
  /** Davet az önce bitti: ağaç biraz bekler. */
  #resting = $state(false);
  #busy = false;
  #idle: ReturnType<typeof setTimeout> | undefined;

  /** Soru, "Kış geldi!" ya da ayar yazılamadı. */
  state = $state<'ask' | 'yes' | 'failed'>('ask');
  /** Dock açık mı: metinde adı geçer. */
  dock = $state(false);

  due = $derived.by(() => {
    void data.minute;
    return this.#ready && !this.#over && winterDue(data.settings, new Date());
  });
  #room = $derived.by(() => {
    const s = this.#s;
    return s.visible && s.island.level === 0 && !s.tree.blocked && !s.stage.on;
  });
  on = $derived.by(() => this.#s.greeter.greeting === 'winter' && this.#room);
  /** Bildirim sahnesi bekler. */
  holds = $derived.by(() => this.#asking || this.#closing || this.on);
  /** Noel ağacı bekler. */
  first = $derived.by(() => this.due || this.#resting || this.#s.greeter.greeting === 'winter');
  #free = $derived.by(() => this.#room && data.settings.island.welcomed && this.#s.greeter.greeting === null);

  constructor(s: IslandShell) {
    this.#s = s;
    $effect(() => {
      if (!this.due) return;
      const timer = setTimeout(() => (this.#ripe = true), WINTER_WAIT_MS);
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
    // Dokunulmadan geçen süre yalnız davet ekrandayken sayılır.
    $effect(() => {
      if (!this.on || this.state !== 'ask') return;
      untrack(this.touch);
      return () => clearTimeout(this.#idle);
    });
  }

  start(): void {
    this.#ready = true;
    if (!inTauri && location.hash.includes('kis')) this.#show(location.hash.includes('dock'));
  }

  /** `Zodyvel.exe --kis-daveti`: sürüme, güne ve önceki cevaba bakmadan gösterir. Düğmeler gerçekten çalışır. */
  preview = async () => {
    const dock = (await call<boolean>('dock_pixel', { set: false })) === true;
    if (!this.#busy && this.#free) this.#show(dock);
  };

  /** Fare davetin üstünde: süre baştan başlar. */
  touch = () => {
    clearTimeout(this.#idle);
    if (this.on && this.state === 'ask') this.#idle = setTimeout(this.no, WINTER_IDLE_MS);
  };

  yes = async () => {
    if (this.#busy || this.state !== 'ask') return;
    this.#busy = true;
    clearTimeout(this.#idle);
    const next = structuredClone($state.snapshot(data.settings));
    next.appearance.layout = 'pixel';
    next.appearance.pixelTone = 'winter';
    next.island.winterAsk = 'done';
    this.#over = true;
    const saved = await saveSettings(next);
    // Dock kapalıysa Rust hiçbir şey yapmaz.
    if (saved) await call('dock_pixel', { set: true });
    this.state = saved ? 'yes' : 'failed';
    this.#busy = false;
    setTimeout(() => this.#end(), WINTER_BYE_MS);
  };

  /** Hayır ya da süre doldu: hiçbir görünüm ayarı değişmez. */
  no = () => {
    if (this.#busy || this.state !== 'ask') return;
    const next = structuredClone($state.snapshot(data.settings));
    next.island.winterAsk = 'done';
    void saveSettings(next);
    this.#end();
  };

  async #try() {
    if (this.#busy) return;
    this.#busy = true;
    this.#asking = true;
    try {
      if (await quiet()) return;
      if ((await call<boolean>('input_away')) === true) {
        // Masada kimse yok: dönünce sorulur. Beklerken bildirimler tutulmaz.
        this.#asking = false;
        await call('input_back');
        await new Promise(resolve => setTimeout(resolve, WINTER_WAIT_MS));
        this.#asking = true;
        if (await quiet()) return;
      }
      const dock = (await call<boolean>('dock_pixel', { set: false })) === true;
      if (this.due && this.#free) this.#show(dock);
    } finally {
      this.#busy = false;
      this.#asking = false;
    }
  }

  #show(dock: boolean) {
    this.dock = dock;
    this.state = 'ask';
    // Uzun süre hapta duran pencerenin belleği kısılmış olabilir.
    void call('island_prewarm');
    this.#s.greeter.winter(true);
  }

  #end() {
    clearTimeout(this.#idle);
    this.#over = true;
    if (this.on && !this.#s.reduce) {
      this.#closing = true;
      setTimeout(() => (this.#closing = false), CLOSE_MS + 20);
    }
    this.#resting = true;
    setTimeout(() => (this.#resting = false), WINTER_REST_MS);
    this.#s.greeter.winter(false);
  }
}
