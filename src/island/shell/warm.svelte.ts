// Şekil ve ısıtma (Island kabuğunun parçası, DERIN 4.4): kırpma geçişi (morph), Rust'a bölge bildirimi,
// içeriğin iki kare geç kurulması ve açılıştan sonra ekranların boşta tek tek ısıtılması.
import { untrack } from 'svelte';
import { call } from '../../lib/ipc';
import type { Tab } from '../../lib/island-machine';
import { isFixed } from '../../lib/tabs';
import { insetFor, MORPH_MS, morphArea, NOTCH, radiusFor, SHRINK_MS, WINDOW, type Size } from '../levels';
import { load } from '../lazy.svelte';
import { TAB_VIEWS } from '../tab-views';
import { union } from '../../lib/calls';
import type { IslandShell } from './shell.svelte';
import { CLOSE_MS, IN_MS } from './stage-times';

const idle = (timeout: number) =>
  new Promise<void>(resolve => (window.requestIdleCallback ? window.requestIdleCallback(() => resolve(), { timeout }) : setTimeout(resolve, 200)));
const frames2 = () => new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));

/** Kapanışta içerik bu süre ekranda kalıp yukarı kalkarak solar, sonra çentik içeriği gelir (Az: kısa). */
export const LEAVE_MS = 200;
export const LEAVE_LESS_MS = 120;

/** Ekranda çizilen sahne; açılırken adanın durumunu iki kare geriden izler. */
type Shown = { level: number; tab: Tab; write?: boolean; search?: boolean; profiles?: boolean };

export class Warmup {
  #s: IslandShell;
  // Büyürken yaylı eğri (hafif taşar), küçülürken kısa ve taşmasız. Geçiş tek başına clip-path'tir:
  // ada her zaman pencere boyutunda durur, yalnız kırpma dikdörtgeni değişir; her karede yerleşim
  // (layout) yapılmaz, içerik yeniden boyanmaz.
  #lastSize: Size = NOTCH;
  grow = $derived.by(() => {
    const s = this.#s.size;
    const g = s.w > this.#lastSize.w || s.h > this.#lastSize.h;
    this.#lastSize = s;
    return g;
  });
  /** Çentiğe dönüş (seviye 0'da küçülme): açık adanın kapanışı ve bildirim haplarının sönmesi. Kendi eğrisi var. */
  collapse = $derived.by(() => this.#s.island.level === 0 && !this.grow);
  /** Bildirim sahnesi (stage.svelte.ts) hareketi kendi zemininde oynatır: sahneye girerken, sahnede ve sahneden
   *  çentiğe dönerken kırpma anında oturur. Sahneden ada açılırken her zamanki gibi büyür. */
  #wasStage = false;
  staged = $derived.by(() => {
    void this.#s.size;
    const on = this.#s.stage.on;
    const was = this.#wasStage;
    this.#wasStage = on;
    return on || (was && this.#s.island.level === 0);
  });
  /** Ada üst kenarla Dock arasında yer değiştirdi: pencere de taşındığı için şekil geçişsiz, yeni yerinde çizilir. */
  #wasDock = false;
  #moved = $derived.by(() => {
    void this.#s.size;
    const dock = this.#s.dock;
    const was = this.#wasDock;
    this.#wasDock = dock;
    return dock !== was;
  });
  morph = $derived.by(() =>
    this.#s.reduce || this.staged || this.#moved ? 0 : this.#s.less ? (this.grow ? MORPH_MS : SHRINK_MS) : this.grow ? MORPH_MS : this.collapse ? CLOSE_MS : SHRINK_MS,
  );
  inset = $derived.by(() => insetFor(this.#s.size, this.#s.dock));
  radius = $derived.by(() => radiusFor(this.#s.size));
  // Boştaki siyah şeritte kenar çizgisi yok; çentikte, peek'te ve açık adada 1 px.
  edge = $derived.by(() => this.#s.island.level === 0 && !this.#s.notch.on && this.#s.greetSize === null ? 0 : 1);
  // Şekil değişirken yalnız dış katman kırpılır (4-Y3a): iç dolgu (.fill, 1 px kenar çizgisi) gizlenir ve dış katman
  // ada rengini alır; varınca dolgu son şekliyle bir kez çizilir. Böylece kare başına kırpma yarıya iner.
  morphing = $state(false);
  #morphTimer: ReturnType<typeof setTimeout> | undefined;
  #reported: Size = NOTCH;
  #sent = '';
  #sentDock = false;
  // Ada bir üst seviyeye açılırken içerik, büyüme başladıktan iki kare sonra kurulur: bileşenlerin ilk
  // çizimi animasyonun ilk karesini geciktirmez. Kapanırken ve bölüm değişirken hemen güncellenir.
  shown = $state<Shown>({ level: 0, tab: 'ai' });
  #mountFrame = 0;
  // Ada açılışı/kapanışı (18.12.2026: "üstten düşerek, direkt kapanmasın"). Kapalıdan açılınca içerik
  // yukarıdan düşer (dropIn). Kapanırken içerik hemen silinmez: LEAVE_MS boyunca yukarı kalkıp solar (leaving),
  // şekil aynı anda çentiğe çekilir; sonra çentik içeriği hafifçe belirir (justClosed). Yarıda tekrar açılırsa
  // içerik geri gelir, baştan kurulmaz. Yalnız transform/opacity; Hareket "Kapalı"da hepsi anında.
  dropIn = $state(false);
  leaving = $state(false);
  justClosed = $state(false);
  #leaveTimer: ReturnType<typeof setTimeout> | undefined;
  // Isıtma: açılıştan kısa süre sonra (boşta) her bölümün mini ve ayrıntı görünümü bir kez görünmeden
  // çizilip kaldırılır. İlk açılıştaki uzun kare (bileşen kodunun ilk derlenmesi, ilk stil hesabı)
  // böylece açılış anına düşmez.
  warm = $state<{ level: 1 | 2; tab: Tab } | null>(null);
  stop = false;

  constructor(s: IslandShell) {
    this.#s = s;
    $effect(() => {
      void this.inset;
      void this.radius;
      const ms = this.morph;
      untrack(() => {
        clearTimeout(this.#morphTimer);
        if (ms <= 0) return void (this.morphing = false);
        this.morphing = true;
        this.#morphTimer = setTimeout(() => (this.morphing = false), ms + 40);
      });
    });
    $effect(() => {
      const size = s.size;
      const level = s.island.level;
      const duration = this.morph;
      void s.calls.area;
      const dock = s.dock;
      untrack(() => {
        // Yer değişti: Rust alanı kendisi taşıdı, aynı alan yeni yeriyle yeniden bildirilir.
        if (dock !== this.#sentDock) this.#sent = '';
        this.#sentDock = dock;
        // Sahnede bölge taşma payıyla başlar, süre dolunca Rust onu kartın kendisine indirir.
        if (s.stage.on) this.#report(level, size, s.stage.size, IN_MS + 60);
        else this.#report(level, duration ? morphArea(this.#reported, size) : size, size, duration + 40);
        this.#reported = size;
      });
    });
    $effect(() => {
      const next = { level: s.island.level, tab: s.tab, write: s.island.write, search: s.island.search, profiles: s.island.profiles };
      untrack(() => {
        cancelAnimationFrame(this.#mountFrame);
        clearTimeout(this.#leaveTimer);
        const was = this.shown.level;
        if (next.level === 0 && was > 0 && !s.reduce) {
          this.leaving = true;
          this.#leaveTimer = setTimeout(() => this.#show(next), s.less ? LEAVE_LESS_MS : LEAVE_MS);
          return;
        }
        if (next.level <= was || s.reduce) this.#show(next);
        else this.#mountFrame = requestAnimationFrame(() => (this.#mountFrame = requestAnimationFrame(() => this.#show(next))));
      });
    });
  }

  #show(next: Shown) {
    const was = this.shown.level;
    this.leaving = false;
    this.dropIn = was === 0 && next.level > 0 && !this.#s.reduce;
    this.justClosed = was > 0 && next.level === 0 && !this.#s.reduce;
    this.shown = next;
    // Belirme yalnız kapanışın hemen ardından: sonraki bildirim değişimleri kendi animasyonlarıyla gelir.
    clearTimeout(this.#settleTimer);
    if (this.justClosed) this.#settleTimer = setTimeout(() => (this.justClosed = false), 400);
  }
  #settleTimer: ReturnType<typeof setTimeout> | undefined;

  // Animasyon sürerken eski ve yeni alanın birleşimi (büyürken yayın taşma payıyla), bitince yalnız
  // yeni alan: ikisi tek çağrıda gider, son alana geçişi Rust zamanında yapar. Arayüzün zamanlayıcısı
  // kısılırsa (ör. odak Ayarlar penceresindeyken) bölge büyük kalıp adanın yanında boş bir şerit
  // bırakmasın. Rust bu alanın dışındaki tıklamaları alttaki uygulamaya geçirir.
  #report(level: number, during: Size, s: Size, ms: number) {
    const width = window.innerWidth || 740;
    // Arama yan hapı ana hapın yanındadır: alan ikisini birden kapsar, sola taşmaz.
    const side = this.#s.calls.area;
    const shift = (width - WINDOW.w) / 2;
    const rect = (r: Size) => {
      const own = this.#s.dock ? { x: 0, y: insetFor(r, true).t, w: r.w, h: r.h } : { x: Math.max(0, (width - r.w) / 2), y: 0, w: r.w, h: r.h };
      return side ? union([own, this.#s.dock ? side : { ...side, x: Math.max(0, side.x + shift) }]) : own;
    };
    const same = during.w === s.w && during.h === s.h;
    const area = { level, ...rect(during), settle: same ? null : { ...rect(s), ms } };
    const key = JSON.stringify(area);
    if (key === this.#sent) return;
    this.#sent = key;
    void call('island_update', area);
  }

  // Önce yalnız görünen sekmelerin parçaları yüklenir (kapalı modülünkiler hiç); sabit sekmenin tek
  // ekranı, AI'nın minisi ve ayrıntısı.
  // Açılış takılması (30.11.2026): eskiden tüm ekranlar aynı karede kuruluyordu (≈15 ekran, hızlı
  // makinede ≈200 ms, 4× yavaşlatmada ≈900 ms tek kare) ve bu kare açılış selamının ortasına düşüyordu.
  // Şimdi selam bittikten sonra, her boşta anında tek ekran kurulur; ada açıksa sıra bekler.
  async prewarm() {
    const s = this.#s;
    // Selam/uyanış/tur bitene kadar bekler (uyanış tıklanana dek sürebilir): zamanlayıcıyla yoklamaz.
    if (s.greeter.greeting) await s.greeter.settled();
    if (this.stop) return;
    const queue: { level: 1 | 2; tab: Tab }[] = s.compact ? s.sade.bar.map(tab => ({ level: 1, tab })) : s.ctx.tabs.flatMap(tab => (isFixed(tab) ? [{ level: 2 as const, tab }] : [{ level: 1 as const, tab }, { level: 2 as const, tab }]));
    for (const item of queue) {
      await Promise.all((s.compact ? s.compactViews(item.tab) : TAB_VIEWS[item.tab]).map(load));
      do await idle(3000);
      // Kapanış animasyonu bitmeden ısıtma çizimi yapılmaz (takılma o kareye düşmesin).
      while ((s.island.level !== 0 || this.leaving) && !this.stop);
      if (s.greeter.greeting === 'winter') await s.greeter.settled();
      if (this.stop) return;
      this.warm = item;
      await frames2();
      this.warm = null;
    }
  }
}
