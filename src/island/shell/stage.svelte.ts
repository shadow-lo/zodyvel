// Bildirim sahnesi (Island kabuğunun parçası; eskiz design/secilen-dock-widget-ada.html bölüm 4, Morf): kart çentikten
// büyüyerek çıkar, sıradaki aynı kartta yer değiştirir, son kart çentiğe toplanır. Burada yalnız durum ve zamanlama
// var; hareketi parts/NoticeStage.svelte oynatır (yalnız transform/opacity). Sahne sürerken adanın kendi kırpma geçişi
// durur: kırpma ve Rust bölgesi kartı taşma payıyla baştan kapsar.
import { tick, untrack } from 'svelte';
import { call, inTauri } from '../../lib/ipc';
import { FINISH_SIZE, IDLE_H, IDLE_PV_W, NOTCH_H, NOTCH_MIN_W, notchShown, notchWidth } from '../../lib/live';
import type { MotionLevel } from '../../lib/motion';
import type { Notice } from '../../lib/notice';
import type { ApprovalRequest } from '../../lib/types';
import { CARD_SIZE, cardSize, DENIED_PAD, DENIED_ROW_H, LIST_PAD, ROW_H, WRITE_H } from '../../lib/notice-card';
import { play } from '../../dock/flip';
import { HIDDEN, NOTCH, WINDOW, type Size } from '../levels';
import type { IslandShell } from './shell.svelte';
import { CLOSE_MS, FOLD_MS, FOLD_WAIT_MS, IN_MS, LESS_MS } from './stage-times';

/** Büyürken yayın en çok taşması (≈%5) bu payın içinde kalır. */
const PAD: Size = { w: 28, h: 14 };
/** Yeni kart geldikten bu kadar sonra Zody göz kırpar. */
const BLINK_MS = 700;
/** Fare karttan çıkınca süre bu kadar sonra yeniden sayılır (kenarda titremesin). */
const HOVER_OUT_MS = 160;
/** Fare "çıktı" olayı bazen ulaşmaz: üstünde sanılan imlecin gerçek yeri bu aralıkla sorulur (yalnız kart üstündeyken). */
const HOVER_CHECK_MS = 1500;
/** Açık liste, fare karttan çıkınca bu kadar sonra toplanır. */
const LIST_OUT_MS = 1200;

const outMs = (m: MotionLevel) => (m === 'full' ? FOLD_WAIT_MS + FOLD_MS : m === 'less' ? LESS_MS : 0);

export class Stage {
  #s: IslandShell;
  /** Çizilen kart; null: sahne kapalı. */
  card = $state.raw<Notice | null>(null);
  /** Karttaki onay isteği; kart toplanırken sıradakininki görünmesin diye burada tutulur. */
  request = $state.raw<ApprovalRequest | null>(null);
  /** Kart çentiğe toplanıyor. */
  leaving = $state(false);
  hover = $state(false);
  /** Kartın altı: sıra listesi ya da yazı kutusu. Yazarken kart yerinde kalır, yeni gelen sıraya girer. */
  mode = $state<'card' | 'list' | 'write'>('card');
  /** Kırpma alanı: hareket sürerken taşma paylı, sonra kartın kendisi. */
  box = $state.raw<Size>(CARD_SIZE);
  /** Ada kapanışı bitti (şekil çentiğe indi): sahne ancak o zaman başlar. */
  #ready = $state(true);
  #outTimer: ReturnType<typeof setTimeout> | undefined;
  #boxTimer: ReturnType<typeof setTimeout> | undefined;
  #hoverTimer: ReturnType<typeof setTimeout> | undefined;
  #blinkTimer: ReturnType<typeof setTimeout> | undefined;

  /** Çentiğin yerini başka bir şey aldı (ses göstergesi, şarj, uzaktan kontrol, tanıtım, kış daveti): bildirim bekler. */
  covered = $derived.by(() => this.#s.notch.osdOn || this.#s.notch.chargeOn || this.#s.notch.remoteOn || this.#s.tour || this.#s.winter.holds);
  want = $derived.by(() => {
    if (this.#s.island.level > 0 || !this.#ready || !this.#s.visible || this.covered) return null;
    return this.mode === 'write' && this.card ? this.card : this.#s.notices.large;
  });
  on = $derived(this.card !== null);
  /** Kartın kendisi; altındaki liste ya da yazı kutusu hariç. */
  face = $derived.by<Size>(() => (this.card?.finish ? FINISH_SIZE : this.card ? cardSize(this.card, this.request) : CARD_SIZE));
  /** Engellenen işlemler kartının oturumu (satırlar canlı: denenen düşer, yenisi eklenir). */
  denied = $derived.by(() => (this.card?.denied ? (this.#s.ctx.agents.find(a => a.id === this.card?.denied?.session) ?? null) : null));
  size = $derived.by<Size>(() => {
    const blocked = this.denied?.denied?.length ?? 0;
    const extra = this.mode === 'write' ? WRITE_H : this.mode === 'list' ? this.#s.notices.rows.length * ROW_H + LIST_PAD : blocked ? blocked * DENIED_ROW_H + DENIED_PAD : 0;
    return { w: this.face.w, h: this.face.h + extra };
  });

  constructor(s: IslandShell) {
    this.#s = s;
    $effect(() => {
      if (s.island.level > 0) return void untrack(() => (this.#ready = false));
      if (untrack(() => this.#ready)) return;
      const timer = setTimeout(() => (this.#ready = true), s.reduce ? 0 : CLOSE_MS + 20);
      return () => clearTimeout(timer);
    });
    $effect(() => {
      const want = this.want;
      untrack(() => this.#go(want));
    });
    // Aynı kart büyüdü ya da küçüldü (liste, yazı kutusu): kırpma alanı da değişir.
    $effect(() => {
      const to = this.size;
      untrack(() => {
        if (this.card && !this.leaving && (to.w !== this.#to?.w || to.h !== this.#to.h)) this.#grow(to);
      });
    });
    // Liste: bekleyen kalmayınca ya da fare karttan çıkınca toplanır.
    $effect(() => {
      if (this.mode !== 'list') return;
      if (!s.notices.waiting) return void (this.mode = 'card');
      if (this.hover) return;
      const timer = setTimeout(() => (this.mode = 'card'), LIST_OUT_MS);
      return () => clearTimeout(timer);
    });
    $effect(() => {
      if (!this.hover || !inTauri) return;
      const timer = setInterval(async () => {
        if (!(await call<boolean>('island_pointer_inside'))) this.hover = false;
      }, HOVER_CHECK_MS);
      return () => clearInterval(timer);
    });
  }

  /** Kartın çıktığı ve toplandığı çentik boyu. */
  get rest(): Size {
    const { view, width } = this.#s.notch;
    if (!notchShown(view)) return this.#s.dock ? HIDDEN : NOTCH;
    if (!view.lead && !view.notice?.held && !view.notice?.small && !view.notice?.denied && !view.bubbles.length && !this.#s.notices.parked) return { w: this.#s.privacy ? IDLE_PV_W : NOTCH_MIN_W, h: IDLE_H };
    return { w: notchWidth(width || 120), h: NOTCH_H };
  }

  #go(want: Notice | null) {
    if (want) {
      const before = this.card;
      clearTimeout(this.#outTimer);
      if (before?.key !== want.key) this.mode = 'card';
      this.leaving = false;
      this.card = want;
      // Yazarken gelen onay sırada bekler; kartın kendi isteği değişmez.
      if (this.mode !== 'write') this.request = this.#s.notices.request;
      if (!before) this.box = NOTCH;
      if (before?.key === want.key && this.size.w <= this.box.w) return;
      this.#grow(this.size);
      clearTimeout(this.#blinkTimer);
      this.#blinkTimer = setTimeout(() => void this.#blink(), BLINK_MS);
      return;
    }
    if (!this.card) return;
    const ms = outMs(this.#s.motion);
    // Ada açıldı ya da çentiğin yerini başka bir şey aldı: toplanma oynatılmaz.
    if (this.#s.island.level > 0 || this.covered || !this.#s.visible || ms === 0) return this.#end();
    if (this.leaving) return;
    this.leaving = true;
    this.#outTimer = setTimeout(() => {
      this.#end();
      void this.#blink();
    }, ms);
  }

  #to: Size | null = null;
  #grow(to: Size) {
    const from = this.box;
    this.#to = to;
    this.box = { w: Math.min(WINDOW.w, Math.max(from.w, to.w + PAD.w)), h: Math.min(WINDOW.h, Math.max(from.h, to.h + PAD.h)) };
    clearTimeout(this.#boxTimer);
    this.#boxTimer = setTimeout(() => (this.box = to), IN_MS + 60);
  }

  #end() {
    clearTimeout(this.#outTimer);
    clearTimeout(this.#boxTimer);
    clearTimeout(this.#hoverTimer);
    clearTimeout(this.#blinkTimer);
    this.card = null;
    this.request = null;
    this.leaving = false;
    this.hover = false;
    this.mode = 'card';
    this.#to = null;
  }

  /** Yeni kart yerine oturunca ve kart toplandıktan sonra Zody bir kez göz kırpar. */
  async #blink() {
    await tick();
    for (const eyes of document.querySelectorAll('.island > .content:not(.warm) .eyes')) {
      if (eyes instanceof SVGElement) play(eyes, [{ transform: 'none' }, { transform: 'scaleY(0.08)' }, { transform: 'none' }], 200, this.#s.motion, { easing: 'ease-in-out', delay: 60 });
    }
  }

  enter = () => {
    clearTimeout(this.#hoverTimer);
    this.hover = true;
  };
  leave = () => {
    clearTimeout(this.#hoverTimer);
    this.#hoverTimer = setTimeout(() => (this.hover = false), HOVER_OUT_MS);
  };
}
