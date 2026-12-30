// Menünün durumu: ne açık, ne seçili. Çizimi Ring.svelte yapar, öğeyi açmak ve pencere dışarının işidir.
import { hit, onHub, outside } from './geometry';
import type { RingItem } from './types';

/** İmleç bu kadar oynamadan hiçbir şey seçilmez (px). */
const DEAD = 14;
/** Açık kategoriden başka dilime geçişte bekleme: ikinci halkaya çapraz giden imleç onu kapatmasın. */
const LEAVE_MS = 90;
/** Açılış bittikten sonra dilim gecikmeleri kalkar. */
const READY_MS = 380;
/** Kapanış solması; durum ondan sonra sıfırlanır. */
const FADE_MS = 200;

export interface RingHost {
  /** Öğe seçildi. Dönen metin (hata ya da bilgi) ortada gösterilir; boşsa menüyü kapatmak dışarının işi. */
  pick(id: string): Promise<string | null>;
  /** Menü kapanmak istiyor. `restore`: odak önceki pencereye dönsün. */
  close(restore: boolean): void;
}

export class RingState {
  items = $state.raw<RingItem[]>([]);
  open = $state(false);
  ready = $state(false);
  /** Seçili dilim, açık kategori ve onun seçili alt öğesi; yoksa -1. */
  sel = $state(-1);
  sub = $state(-1);
  subSel = $state(-1);
  message = $state<string | null>(null);

  readonly item = $derived(this.items[this.sel] ?? null);
  readonly group = $derived(this.items[this.sub]?.items ?? null);
  readonly current = $derived(this.group?.[this.subSel] ?? this.item);

  #host: RingHost;
  #from: { x: number; y: number } | null = null;
  #leave: ReturnType<typeof setTimeout> | undefined;
  #phase: ReturnType<typeof setTimeout> | undefined;
  #opens = 0;

  constructor(host: RingHost) {
    this.#host = host;
  }

  /** `x, y`: imlecin merkeze göre yeri. Ekran kenarında merkez kaydığı için sıfır olmayabilir. */
  show(x: number, y: number) {
    this.#reset();
    this.#opens++;
    this.#from = { x, y };
    this.open = true;
    this.#phase = setTimeout(() => (this.ready = true), READY_MS);
  }

  /** Açıkken gelen içerik: seçim yerinde kalır; seçili kategori yeni dolduysa ikinci halkası açılır. */
  update(items: RingItem[]) {
    this.items = items;
    if (this.open && this.sel >= 0 && this.sub < 0) this.#settle();
  }

  hide() {
    clearTimeout(this.#leave);
    clearTimeout(this.#phase);
    this.open = false;
    this.#phase = setTimeout(() => this.#reset(), FADE_MS);
  }

  #reset() {
    clearTimeout(this.#leave);
    clearTimeout(this.#phase);
    this.ready = false;
    this.sel = this.sub = this.subSel = -1;
    this.message = null;
  }

  move(x: number, y: number) {
    if (!this.open || !this.items.length) return;
    if (this.#from) {
      if (Math.hypot(x - this.#from.x, y - this.#from.y) < DEAD) return;
      this.#from = null;
    }
    const to = hit(x, y, this.items.length, this.group ? { item: this.sub, count: this.group.length } : null);
    this.#select(to.item, to.sub);
  }

  click(x: number, y: number) {
    if (!this.open) return;
    if (outside(x, y, this.sub >= 0) || onHub(x, y)) return this.#host.close(true);
    this.#from = null;
    this.move(x, y);
    this.#settle();
    this.fire();
  }

  /** Basılı tutulan tuş bırakıldı: bir şey seçiliyse açılır, değilse menü açık kalır. */
  release() {
    if (this.open && this.current) {
      this.#settle();
      this.fire();
    }
  }

  /** Tuşu kullandıysa `true`. */
  key(key: string): boolean {
    if (!this.open) return false;
    const n = this.items.length;
    if (key === 'Escape') this.#host.close(true);
    else if (!n) return false;
    else if (key === 'Enter') {
      if (this.group && this.subSel < 0) this.#select(this.sub, 0);
      else this.fire();
    } else if (key === 'ArrowRight' || key === 'ArrowLeft') {
      const d = key === 'ArrowRight' ? 1 : -1;
      if (this.group && this.subSel >= 0) this.#select(this.sub, (this.subSel + d + this.group.length) % this.group.length);
      else {
        this.#select(this.sel < 0 ? (d > 0 ? 0 : n - 1) : (this.sel + d + n) % n, -1);
        this.#settle();
      }
    } else if (key === 'ArrowUp') {
      if (this.group && this.subSel < 0) this.#select(this.sub, 0);
    } else if (key === 'ArrowDown') {
      if (this.subSel >= 0) this.#select(this.sub, -1);
    } else return false;
    return true;
  }

  fire() {
    const it = this.current;
    if (!it || it.items) return;
    const mine = this.#opens;
    void this.#host.pick(it.id).then((text) => {
      if (text && this.open && mine === this.#opens) this.message = text;
    });
  }

  #select(item: number, sub: number) {
    if (item === this.sel && sub === this.subSel) return;
    clearTimeout(this.#leave);
    this.message = null;
    this.sel = item;
    this.subSel = sub;
    if (this.sub >= 0 && item !== this.sub) this.#leave = setTimeout(() => this.#settle(), LEAVE_MS);
    else this.#settle();
  }

  /** İkinci halkayı seçime uydurur. */
  #settle() {
    clearTimeout(this.#leave);
    this.sub = this.item?.items?.length ? this.sel : -1;
  }
}
