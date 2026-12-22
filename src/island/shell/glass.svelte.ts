// Ada camı (Sekmeler teması). Windows bulanıklığı bu pencerede pencere bölgesini yok sayıp adanın dışında kare bir
// çerçeve bıraktığı için kullanılmıyor (src-tauri/src/island_glass.rs). Adanın arkasındaki ekranın küçük bir örneği
// alınır; Island.svelte onu tuvale çizer, CSS bulanıklaştırır ve adanın kendi şekli kırpar. Arkada uygulama varsa
// cam onun rengini kendiliğinden alır. Örnek yoksa (ilk açılış, hata) koyu düz zemin.
// 17.12.2026: fareyle gelince açılan ara boy / mini pencere de camdır; küçük çentik hap hâlinde simsiyah kalır.
import { call, inTauri } from '../../lib/ipc';
import { data } from '../../lib/store.svelte';
import { themeOf } from '../../lib/theme';
import type { IslandShell } from './shell.svelte';

export interface Shot {
  w: number;
  h: number;
  seq: number;
  rgba: number[];
}

/** Çentik genişlemişken (ara boy, mini) arka plan örneği bu aralıkla yenilenir (arkadaki uygulama değişince cam da değişsin).
 *  Görüntü aynıysa Rust boş döner, arayüz hiçbir şey çizmez. Küçük hapta ve çentik gizliyken hiç çalışmaz. */
export const NOTCH_GLASS_MS = 4_000;

export class IslandGlass {
  /** Bu temada cam seçili mi (Görünüm › Ada zemini). */
  enabled = $derived(themeOf(data.settings.appearance.layout).glass && data.settings.appearance.glass !== false);
  /** Son örnek. */
  shot = $state<Shot | null>(null);
  /** Kapalı adada fareyle açılan ara boy / mini pencere: cam (küçük hap simsiyah kalır). */
  #peek = $derived.by(() => this.#s.island.level === 0 && this.#s.notch.on && this.#s.notch.peekKey !== null && this.#s.notch.miniKind !== null);
  notch = $derived.by(() => this.enabled && this.#peek && this.shot !== null);
  /** Cam şu an çiziliyor: ada açık ya da çentik genişlemiş, örnek var. */
  live = $derived.by(() => this.enabled && this.shot !== null && (this.#s.island.level > 0 || this.#s.warm.leaving || this.#peek));

  #s: IslandShell;
  #seq = 0;

  constructor(s: IslandShell) {
    this.#s = s;
    $effect(() => {
      const on = this.enabled;
      if (!on) this.shot = null;
      if (inTauri) void call('island_glass', { on });
    });
    // Açılınca örneği al. Rust onu bölge büyümeden önce çeker; yanıt birkaç kare sonra gelir, o arada eski örnek
    // (aynı yer, genelde aynı arka plan) görünür.
    $effect(() => {
      if (!inTauri || !this.enabled || s.island.level === 0) return;
      const timer = window.setTimeout(() => void this.#fetch(false), 30);
      return () => window.clearTimeout(timer);
    });
    // Ara boy ve mini pencere: açılınca, başka hapa geçince ve açık kaldıkça ara sıra yeniden
    // örnek alınır. Rust okuma süresince adayı ekran yakalamasından çıkarır: örnekte çentiğin kendisi yoktur.
    $effect(() => {
      if (!inTauri || !this.enabled || !this.#peek) return;
      void s.notch.peekKey;
      const first = window.setTimeout(() => void this.#fetch(true), 30);
      const every = window.setInterval(() => void this.#fetch(true), NOTCH_GLASS_MS);
      return () => {
        window.clearTimeout(first);
        window.clearInterval(every);
      };
    });
  }

  async #fetch(fresh: boolean): Promise<void> {
    const shot = await call<Shot | null>('island_shot', { after: this.#seq, fresh });
    if (!shot || !this.enabled) return;
    this.#seq = shot.seq;
    this.shot = shot;
  }
}
