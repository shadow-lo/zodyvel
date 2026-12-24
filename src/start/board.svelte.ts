// Karo alanının durumu ve düzenlemesi: sürükleme, boy çekme, klavye. Hesaplar widgets.ts'te (saf), burada yalnız olaylar.
// Düzenlenen yerleşim taslaktır; düzenleme bitince ya da menü kapanınca bir kez kaydedilir. Hareket yalnız
// transform/opacity (dock/flip.ts); boşta hiçbir şey çalışmaz.
import { tick } from 'svelte';
import { play, shift, snap, type Snap } from '../dock/flip';
import type { MotionLevel } from '../lib/motion';
import type { StartWidgets } from '../lib/types';
import type { Feeds } from './model';
import type { StartView } from './view';
import { add, dragSizes, dropAt, gripSize, GRID, merge, nudge, put, remove, resize, SIZES, tileOf, visible, zoneOf, zonesOf, type Rect, type Size, type WidgetId, type ZoneId, type Zones } from './widgets';

/** Bu kadar oynamadan basış tıklamadır. */
const DRAG_FROM = 6;
/** İmleç alanın bu kadar dışındayken de alanda sayılır. */
const REACH = 14;
const NO_ROOM = 'Yer kalmadı. Önce bir widget kaldır ya da küçült.';

interface Host {
  look: () => StartView['look'];
  /** Açık modüller. */
  on: () => Feeds;
  motion: () => MotionLevel;
  /** Menünün kartı. */
  root: () => HTMLElement | undefined;
  say: (note: string) => void;
  save: (next: StartWidgets) => Promise<boolean>;
}

interface Press {
  id: WidgetId;
  x: number;
  y: number;
  /** İmlecin öğe içindeki yeri. */
  dx: number;
  dy: number;
  rect: DOMRect;
  /** Listeden geliyor. */
  fresh: boolean;
  /** Köşe tutamağı: boy çekiliyor. */
  grip: boolean;
}

export class Board {
  #host: Host;
  #press: Press | null = null;
  #before: StartWidgets | null = null;
  #moved = false;
  /** Sürüklenen karo imlecin altındaki (kendininkinden başka) alana sığmadı. */
  #full = false;

  /** Kayıtlı yerleşim (ayarlar). */
  saved = $state.raw<StartWidgets>();
  /** Düzenlenen yerleşim; null: düzenleme kapalı. */
  draft = $state.raw<StartWidgets | null>(null);
  selected = $state<WidgetId | null>(null);
  /** Sürüklenen karo; kopyası (`ghost`) imleci izler. */
  drag = $state<{ id: WidgetId; fresh: boolean; size: Size; w: number; h: number } | null>(null);
  ghost = $state<HTMLElement>();

  editing = $derived(this.draft !== null);
  zones = $derived.by<Zones>(() => visible(this.draft ?? this.saved, this.#host.look(), this.#host.on()));
  ids = $derived(Object.values(this.zones).flatMap(list => list.map(t => t.id)));
  hidden = $derived((this.draft ?? this.saved)?.hidden ?? false);

  constructor(host: Host) {
    this.#host = host;
  }

  edit() {
    if (this.draft) return;
    this.draft = this.#base();
    this.selected = this.ids[0] ?? null;
  }

  /** Düzenlemeyi bitirir ve değiştiyse kaydeder; kaydedilemezse eskisi kalır. */
  async done() {
    this.up(true);
    const next = this.draft;
    this.draft = null;
    this.selected = null;
    if (next) await this.#store(next);
  }

  /** "Boş kalsın". */
  hide() {
    void this.#store({ ...this.#base(), hidden: true });
  }

  /** Bu görünümün yerleşimi varsayılana döner; öbürüne dokunulmaz. */
  restore() {
    if (!this.draft) return;
    const next = { ...this.draft, hidden: false };
    for (const zone of zonesOf(this.#host.look())) next[zone] = null;
    this.selected = null;
    this.#host.say('');
    void this.#show(() => (this.draft = next));
  }

  /** Listedeki öğe: ekler ya da kaldırır. */
  toggle(id: WidgetId) {
    if (this.#wasDrag()) return;
    if (this.ids.includes(id)) return this.remove(id);
    const next = add(this.zones, id);
    if (!next) return this.#host.say(NO_ROOM);
    this.selected = id;
    void this.#set(next);
  }

  /** Düzenleme dışında (sağ tık menüsü) hemen kaydeder. */
  remove(id: WidgetId) {
    if (this.selected === id) this.selected = null;
    const next = remove(this.zones, id);
    if (this.draft) void this.#set(next);
    else void this.#show(() => this.#store(merge(this.saved, next, this.#host.on())));
  }

  can(id: WidgetId, size: Size): boolean {
    return resize(this.zones, id, size) !== null;
  }

  resize(id: WidgetId, size: Size): boolean {
    const next = resize(this.zones, id, size);
    if (!next) return false;
    this.selected = id;
    if (tileOf(this.zones, id)?.size !== size) void this.#set(next);
    return true;
  }

  select(id: WidgetId) {
    if (!this.#wasDrag()) this.selected = id;
  }

  /** Karonun üstündeyken basılan tuş; kullanıldıysa true. */
  key(key: string, id: WidgetId): boolean {
    const dir = ({ ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 } as Record<string, 1 | -1>)[key];
    if (dir) {
      const next = nudge(this.zones, id, dir);
      this.selected = id;
      if (next) void this.#set(next).then(() => this.focus(id));
    } else if (key === '+' || key === '-') {
      const size = SIZES[SIZES.indexOf(tileOf(this.zones, id)!.size) + (key === '+' ? 1 : -1)];
      if (size && !this.resize(id, size)) this.#host.say('Bu boya yer yok.');
    } else if (key === 'Delete') {
      const i = this.ids.indexOf(id);
      const beside = this.ids[i + 1] ?? this.ids[i - 1];
      this.remove(id);
      void tick().then(() => this.focus(beside));
    } else if (key === 'Enter' || key === ' ') {
      this.selected = id;
    } else return false;
    return true;
  }

  /** Karoya, yoksa listenin ilk öğesine odaklanır. */
  focus(id?: WidgetId) {
    const root = this.#host.root();
    const el = (id && root?.querySelector<HTMLElement>(`[data-w="${id}"]`)) || root?.querySelector<HTMLElement>('[data-lib]');
    el?.focus({ preventScroll: true });
  }

  // ───────────────────────────── fare ─────────────────────────────

  press(e: PointerEvent, id: WidgetId, from: 'tile' | 'list' | 'grip') {
    this.#moved = false;
    if (!this.draft || e.button !== 0 || (from === 'list' && this.ids.includes(id))) return;
    const el = e.currentTarget as HTMLElement;
    const rect = (from === 'grip' ? el.closest<HTMLElement>('[data-w]')! : el).getBoundingClientRect();
    this.#press = { id, x: e.clientX, y: e.clientY, dx: e.clientX - rect.left, dy: e.clientY - rect.top, rect, fresh: from === 'list', grip: from === 'grip' };
  }

  async move(e: PointerEvent) {
    const p = this.#press;
    const root = this.#host.root();
    if (!p || !root || !this.draft) return;
    if (p.grip) return this.#pull(p, e, root);
    if (!this.drag) {
      if (Math.hypot(e.clientX - p.x, e.clientY - p.y) < DRAG_FROM) return;
      // Öğe yeniden çizilse de olaylar gelmeye devam etsin.
      root.setPointerCapture(e.pointerId);
      const cell = this.#cell(root, zonesOf(this.#host.look())[0]!);
      const [w, h] = p.fresh && cell ? [cell.w, cell.h] : [p.rect.width, p.rect.height];
      if (p.fresh) [p.dx, p.dy] = [w / 2, h / 2];
      this.#moved = true;
      this.#before = this.draft;
      this.drag = { id: p.id, fresh: p.fresh, size: tileOf(this.zones, p.id)?.size ?? 'M', w, h };
      await tick();
    }
    const drag = this.drag;
    if (!drag || !this.#press) return;
    if (this.ghost) {
      const base = root.getBoundingClientRect();
      this.ghost.style.transform = `translate(${e.clientX - base.left - p.dx}px, ${e.clientY - base.top - p.dy}px) scale(1.03)`;
    }
    this.#full = false;
    const zone = zoneAt(root, e);
    if (!zone) {
      // Listeden alınan, bırakılmadan alandan çıktı: eklenmemiş sayılır.
      if (drag.fresh && this.ids.includes(drag.id)) void this.#set(remove(this.zones, drag.id));
      return;
    }
    const id = zone.dataset.zone as ZoneId;
    const at = dropAt(rects(zone, drag.id), local(zone, e));
    if (this.zones[id]!.findIndex(t => t.id === drag.id) === at) return;
    const next = put(this.zones, drag.id, id, at, dragSizes(this.zones, drag.id, id, drag.size));
    if (next) void this.#set(next);
    else this.#full = zoneOf(this.zones, drag.id) !== id;
  }

  /** Bırakma; `cancel` sürüklemenin başına döner. Sürükleme varsa true. */
  up(cancel = false): boolean {
    const drag = this.drag;
    const before = this.#before;
    this.#press = null;
    this.#before = null;
    // Sürüklemenin ardından gelen tıklama sayılmaz; sonrakiler sayılır.
    if (this.#moved) setTimeout(() => (this.#moved = false));
    if (!drag) return false;
    this.drag = null;
    if (cancel && before) void this.#show(() => (this.draft = before));
    else {
      if (this.ids.includes(drag.id)) this.selected = drag.id;
      if (this.#full) this.#host.say(NO_ROOM);
    }
    this.#full = false;
    return true;
  }

  #pull(p: Press, e: PointerEvent, root: HTMLElement) {
    const zone = zoneOf(this.zones, p.id);
    const cell = zone && this.#cell(root, zone);
    if (!cell) return;
    this.#moved = true;
    const want = gripSize(e.clientX - p.rect.left, e.clientY - p.rect.top, cell);
    if (!this.resize(p.id, want) && want === 'L') this.resize(p.id, 'M');
  }

  #wasDrag(): boolean {
    const was = this.#moved;
    this.#moved = false;
    return was;
  }

  #cell(root: HTMLElement, id: ZoneId): { w: number; h: number } | null {
    const el = root.querySelector<HTMLElement>(`[data-zone="${id}"]`);
    return el && { w: el.offsetWidth / GRID[id].cols, h: el.offsetHeight / GRID[id].rows };
  }

  // ───────────────────────────── yerleşme ─────────────────────────────

  #base(): StartWidgets {
    return this.saved ?? merge(undefined, {}, this.#host.on());
  }

  async #store(next: StartWidgets) {
    const old = this.saved;
    if (JSON.stringify(next) === JSON.stringify(this.#base())) return;
    this.saved = next;
    if (!(await this.#host.save(next)) && this.saved === next) this.saved = old;
  }

  #set(next: Zones): Promise<void> {
    this.#host.say('');
    return this.#show(() => (this.draft = { ...merge(this.draft ?? undefined, next, this.#host.on()), hidden: false }));
  }

  /** Değişikliği yapar; karolar eski yerlerinden kayar, gelen belirir. */
  async #show(change: () => unknown): Promise<void> {
    const root = this.#host.root();
    const before = root && tilesOf(root);
    change();
    await tick();
    if (!root || !before) return;
    const motion = this.#host.motion();
    for (const tile of root.querySelectorAll('[data-w]')) for (const a of tile.getAnimations({ subtree: true })) if (a.id === 'flip') a.cancel();
    for (const [key, now] of tilesOf(root)) {
      const old = before.get(key);
      if (!old) {
        play(now.el, [{ transform: 'scale(0.92)', opacity: 0 }, { transform: 'none', opacity: 1 }], 200, motion);
        continue;
      }
      const from = shift(old.box, now.box);
      if (from) play(now.el, [{ transform: from }, { transform: 'none' }], 240, motion);
      const inside = now.el.firstElementChild;
      if (inside && Math.abs(old.box.right - old.box.left - (now.box.right - now.box.left)) > 2) play(inside, [{ opacity: 0 }, {}], 200, motion);
    }
  }
}

/** Karoların o anki yeri (`data-k="w-…"`, süren hareket dahil). */
const tilesOf = (root: HTMLElement): Snap => new Map([...snap(root)].filter(([key]) => key.startsWith('w-')));

function zoneAt(root: HTMLElement, e: PointerEvent): HTMLElement | undefined {
  return [...root.querySelectorAll<HTMLElement>('[data-zone]')].find(el => {
    const r = el.getBoundingClientRect();
    return r.width > 0 && e.clientX > r.left - REACH && e.clientX < r.right + REACH && e.clientY > r.top - REACH && e.clientY < r.bottom + REACH;
  });
}

/** Alandaki öbür karoların yeri, sırayla (süren hareket sayılmaz). */
function rects(zone: HTMLElement, except: WidgetId): Rect[] {
  return [...zone.querySelectorAll<HTMLElement>('[data-w]')].filter(el => el.dataset.w !== except).map(el => ({ left: el.offsetLeft, top: el.offsetTop, width: el.offsetWidth, height: el.offsetHeight }));
}

function local(zone: HTMLElement, e: PointerEvent): { x: number; y: number } {
  const r = zone.getBoundingClientRect();
  return { x: e.clientX - r.left, y: e.clientY - r.top };
}
