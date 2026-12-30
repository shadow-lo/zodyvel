// Çember menü düzenleyicisinin durumu: liste, seçim, sürükleme, geri alma ve kayıt. Her değişiklik kendiliğinden kaydedilir.
import { untrack } from 'svelte';
import { call, callOrThrow, inTauri, on } from '../../lib/ipc';
import { MAX_ITEMS, MAX_SUB, MIN_ITEMS } from '../../ring/geometry';
import { aim, COLORS, dropped, entryOf, find, fitsInside, holds, insert, lift, newGroup, nodeOf, patch, shift, shown, tooFew, without, type Drag, type Node, type Source } from './model';

interface View {
  session: number;
  items: Source[];
  broken: boolean;
  own: Source[];
  folders: Source[];
}

/** Bilgisayardan sürüklenen dosya; yer, pencerenin sol üst köşesine göre. */
type FileDrag =
  | { phase: 'over'; x: number; y: number }
  | { phase: 'leave' }
  | { phase: 'drop'; x: number; y: number; more: boolean; source: Source | null; error: string | null };

export type Tab = 'own' | 'app' | 'file' | 'web';

const UNDO = 40;
/** Ad yazılırken kayıt bu kadar bekler. */
const TYPING_MS = 400;
const TOAST_MS = 3200;
/** Dosya sürüklenirken ortada duran geçici öğe. */
const FILE: Source = { key: '', same: -1, kind: 'file', name: 'Dosya', note: '', icon: 'file', color: '#ffd160', drawn: false, closed: false, items: null };

const full = (max: number, group: boolean) => (group ? `Kategori dolu, en çok ${max} öğe` : `İlk halka dolu, en çok ${max} öğe`);

export class RingEditor {
  list = $state.raw<readonly Node[]>([]);
  sel = $state<string | null>(null);
  drag = $state.raw<Drag | null>(null);
  /** Sürüklenen, bilgisayardan gelen dosya. */
  file = $state(false);
  tab = $state<Tab>('own');
  /** Seçili öğe düzenlenirken bile ekleme listesi açılabilir. */
  adding = $state(true);
  ready = $state(false);
  broken = $state(false);
  error = $state<string | null>(null);
  /** Son değişikliğin kaydı; hiç değişiklik yoksa `idle`. */
  saving = $state<'idle' | 'busy' | 'done'>('idle');
  /** Son kayıt neden yazılamadı; bir sonraki başarılı kayda kadar ekranda durur. */
  failed = $state<string | null>(null);
  toast = $state({ text: '', on: false });
  /** Geri alınca artar; ad kutusu yeni adı buradan öğrenir. */
  epoch = $state(0);
  own = $state.raw<Source[]>([]);
  folders = $state.raw<Source[]>([]);
  /** İlk istekte okunur. */
  apps = $state.raw<Source[] | null>(null);
  icons = $state<Record<number, string>>({});

  #past = $state.raw<(readonly Node[])[]>([]);
  readonly canUndo = $derived(this.#past.length > 0);
  readonly found = $derived(find(this.list, this.sel));
  readonly view = $derived<readonly Node[]>(this.drag ? shown(this.drag) : this.list);
  /** İkinci halkası açık olan kategori. */
  readonly open = $derived(this.drag ? this.drag.open : (this.found?.parent?.id ?? (this.found?.node.items ? this.sel : null)));
  /** Eklenecek yer: seçili kategori, yoksa ilk halka. */
  readonly target = $derived(find(this.list, this.open)?.node ?? null);

  #session = 0;
  #alive = true;
  /** Art arda gelen aynı tür değişiklik (ad yazmak) tek geri alma olur. */
  #typing: string | null = null;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #toastTimer: ReturnType<typeof setTimeout> | undefined;
  #saving: Promise<void> = Promise.resolve();
  #saved: readonly Node[] = [];
  #loadingApps = false;
  #asked = new Set<number>();
  #queue: { key: string; same: number }[] = [];
  #off: () => void;

  constructor() {
    this.#off = on<FileDrag>('cember://drag', d => this.#onfile(d));
    void this.load();
  }

  /** Sahnenin sol üstünden (px) halkanın ortasına göre çizim birimine; sahnenin dışında null. Sahne bileşeni verir. */
  toRing: (x: number, y: number) => readonly [number, number] | null = () => null;

  async load() {
    this.error = null;
    try {
      const view = inTauri ? await callOrThrow<View>('cember_edit_open') : (await import('./demo')).demoView();
      if (!this.#alive) return void call('cember_edit_close', { session: view.session });
      this.#session = view.session;
      this.list = this.#saved = view.items.map(nodeOf);
      this.own = view.own;
      this.folders = view.folders;
      this.broken = view.broken;
      this.apps = null;
      this.#past = [];
      this.drag = null;
      this.choose(null);
      this.ready = true;
      for (const n of this.list) for (const it of [n, ...(n.items ?? [])]) this.needIcon(it);
      if (this.tab === 'app') void this.loadApps();
    } catch (e) {
      this.error = String(e);
    }
  }

  /** Sayfa kapandı: bekleyen kayıt yazılır, sonra Rust tarafı da bırakır. */
  destroy() {
    this.#alive = false;
    this.#off();
    clearTimeout(this.#toastTimer);
    this.#queue = [];
    this.#flush();
    const session = this.#session;
    if (session) void this.#saving.then(() => call('cember_edit_close', { session }));
  }

  say(text: string) {
    this.toast = { text, on: true };
    clearTimeout(this.#toastTimer);
    this.#toastTimer = setTimeout(() => (this.toast.on = false), TOAST_MS);
  }

  choose(id: string | null) {
    this.#typing = null;
    this.sel = id;
    this.adding = !id;
  }

  /** `typing`: ad yazılıyor; kayıt bekler, geri alma tek adım olur. */
  #commit(next: readonly Node[], typing: string | null = null): boolean {
    if (tooFew(this.list, next)) {
      this.say(`İlk halkada en az ${MIN_ITEMS} öğe kalmalı`);
      return false;
    }
    if (!typing || typing !== this.#typing) this.#past = [...this.#past.slice(1 - UNDO), this.list];
    this.#typing = typing;
    this.list = next;
    if (this.sel && !this.found) this.choose(null);
    this.#later(typing ? TYPING_MS : 0);
    return true;
  }

  #later(ms: number) {
    this.saving = 'busy';
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.#flush(), ms);
  }

  /** Kaydet düğmesi: bekleyen varsa hemen yazar, sonucu söyler. */
  async save() {
    this.#flush();
    await this.#saving;
    if (this.#alive && !this.failed) this.say('Çember kaydedildi');
  }

  /** Yazılan ad bekletilmez: kutudan çıkıldı ya da pencere arkaya geçti. */
  hurry() {
    if (this.saving === 'busy') this.#flush();
  }

  /** Kayıtlar sırayla gider; beklerken gelen değişiklikler son hâliyle tek kayıt olur. */
  #flush() {
    clearTimeout(this.#timer);
    this.#saving = this.#saving.then(async () => {
      const list = this.list;
      try {
        if (list !== this.#saved && inTauri) await callOrThrow('cember_edit_save', { items: list.map(entryOf) });
        this.#saved = list;
        this.broken = false;
        this.failed = null;
        if (list === this.list) this.saving = 'done';
      } catch (e) {
        if (!this.#alive) return;
        await this.load();
        this.saving = 'idle';
        this.failed = String(e);
      }
    });
  }

  undo() {
    const last = this.#past.at(-1);
    if (!last || this.drag) return;
    this.#past = this.#past.slice(0, -1);
    this.#typing = null;
    this.list = last;
    this.epoch++;
    if (this.sel && !this.found) this.choose(null);
    this.#later(0);
  }

  /** Öğe zaten eklenecek yerde mi. */
  has(s: Source): boolean {
    return holds((fitsInside(s) && this.target?.items) || this.list, s);
  }

  /** Eklenebiliyorsa null, değilse nedeni. */
  #refuse(s: Source): string | null {
    if (s.closed) return 'Bu özellik kapalı. Ayarlardan açınca eklenir.';
    return this.has(s) ? 'Zaten halkada' : null;
  }

  add(s: Source) {
    const no = this.#refuse(s);
    if (no) return this.say(no);
    const node = nodeOf(s);
    const group = this.target?.kind === 'group' && fitsInside(node) ? this.target : null;
    const row = group?.items ?? this.list;
    const max = group ? MAX_SUB : MAX_ITEMS;
    if (row.length >= max) return this.say(full(max, !!group));
    this.#commit(insert(this.list, node, { parent: group?.id ?? null, index: row.length }));
    this.needIcon(node);
    if (node.items) this.say(`${node.name} halkaya eklendi`);
    if (this.target && !group) this.choose(null);
  }

  addGroup() {
    if (this.list.length >= MAX_ITEMS) return this.say(full(MAX_ITEMS, false));
    const node = newGroup('Yeni kategori', COLORS[this.list.length % COLORS.length]!);
    this.#commit([...this.list, node]);
    this.choose(node.id);
  }

  remove(id: string) {
    const f = find(this.list, id);
    if (!f || !this.#commit(without(this.list, id))) return;
    this.choose(f.parent?.id ?? null);
    this.say(`${f.node.name} çıkarıldı`);
  }

  shift(id: string, by: 1 | -1) {
    const next = shift(this.list, id, by);
    if (next) this.#commit(next);
  }

  /** Öğeyi kategoriye (ya da null ile ilk halkaya) taşır. */
  place(id: string, parent: string | null) {
    const f = find(this.list, id);
    if (!f || (f.parent?.id ?? null) === parent) return;
    const rest = without(this.list, id);
    const row = find(rest, parent)?.node.items ?? rest;
    const max = parent ? MAX_SUB : MAX_ITEMS;
    if (row.length >= max) this.say(full(max, !!parent));
    else this.#commit(insert(rest, f.node, { parent, index: row.length }));
  }

  rename(id: string, text: string) {
    const node = find(this.list, id)?.node;
    if (node) this.#commit(patch(this.list, id, { name: text.trim() || node.first }), id);
  }

  /** Seçili öğenin adı; izlenmez, yazarken kutuyu değiştirmesin. */
  nameNow = (): string => untrack(() => this.found?.node.name ?? '');

  dress(id: string, change: Partial<Pick<Node, 'icon' | 'color' | 'drawn'>>) {
    this.#commit(patch(this.list, id, change));
  }

  async recommend() {
    const first = inTauri ? await call<Source[]>('cember_edit_first') : (await import('./demo')).demoView().items;
    if (!first?.length || this.drag) return;
    if (!this.#commit(first.map(nodeOf))) return;
    this.choose(null);
    this.say('Önerilen düzen kuruldu. Geri al, senin düzenini getirir.');
    for (const n of this.list) for (const it of [n, ...(n.items ?? [])]) this.needIcon(it);
  }

  // ── sürükleme

  /** Sürükleme başlar; eklenemeyen öğe başlamaz, nedeni yazılır. */
  begin(item: Node | Source, own: boolean): boolean {
    if (!own) {
      const no = this.#refuse(item as Source);
      if (no) {
        this.say(no);
        return false;
      }
    }
    this.#typing = null;
    this.drag = lift(this.list, own ? (item as Node) : nodeOf(item as Source), own, this.open);
    return true;
  }

  /** `x, y`: pencereye göre. */
  move(x: number, y: number) {
    const drag = this.drag;
    if (!drag) return;
    const at = this.toRing(x, y);
    const next = at ? aim(drag, ...at) : { at: null, into: null };
    if (next.into !== drag.into || next.at?.index !== drag.at?.index || next.at?.parent !== drag.at?.parent) this.drag = { ...drag, ...next };
  }

  cancel() {
    this.drag = null;
    this.file = false;
  }

  drop() {
    const drag = this.drag;
    if (!drag) return;
    const next = dropped(this.list, drag);
    const group = find(this.list, drag.into)?.node;
    this.cancel();
    if (next === this.list || !this.#commit(next)) return;
    if (!drag.own) this.needIcon(drag.item);
    if (group) this.say(`${drag.item.name}, ${group.name} içine kondu`);
    else if (!drag.at) this.say(`${drag.item.name} çıkarıldı`);
    else if (drag.own && !this.adding) this.choose(drag.item.id);
  }

  #onfile(d: FileDrag) {
    if (!this.ready || (this.drag && !this.file)) return;
    if (d.phase === 'leave') return this.cancel();
    if (this.toRing(d.x, d.y)) {
      if (!this.drag) this.file = this.begin(FILE, false);
      this.move(d.x, d.y);
    } else this.cancel();
    if (d.phase !== 'drop' || !this.drag) return;
    const no = d.source ? this.#refuse(d.source) : d.error;
    if (no) {
      this.cancel();
      return this.say(no);
    }
    this.drag = { ...this.drag, item: { ...nodeOf(d.source!), id: this.drag.item.id } };
    this.drop();
    if (d.more) this.say('Dosyalar tek tek eklenir.');
  }

  // ── ekleme listeleri

  async loadApps() {
    if (this.apps || this.#loadingApps) return;
    this.#loadingApps = true;
    this.apps = (inTauri ? await call<Source[]>('cember_edit_apps') : (await import('./demo')).demoApps()) ?? [];
    this.#loadingApps = false;
  }

  async pick(folder: boolean) {
    try {
      const got = await callOrThrow<Source | null>('cember_edit_pick', { folder });
      if (got && this.#alive) this.add(got);
    } catch (e) {
      this.say(String(e));
    }
  }

  /** Eklendiyse `true`. */
  async web(address: string): Promise<boolean> {
    try {
      this.add(await callOrThrow<Source>('cember_edit_web', { address }));
      return true;
    } catch (e) {
      this.say(String(e));
      return false;
    }
  }

  /** Uygulamanın kendi simgesi; istekler sırayla gider, gelene kadar çizim durur. */
  needIcon({ kind, key, same }: Pick<Node, 'kind' | 'key' | 'same'>) {
    if (kind !== 'app' || !key || !inTauri || this.#asked.has(same)) return;
    this.#asked.add(same);
    this.#queue.push({ key, same });
    if (this.#queue.length === 1) void this.#fetch();
  }

  async #fetch() {
    for (let next = this.#queue[0]; next; next = this.#queue[0]) {
      const image = await call<string | null>('cember_edit_icon', { key: next.key });
      if (image) this.icons[next.same] = image;
      this.#queue.shift();
    }
  }
}
