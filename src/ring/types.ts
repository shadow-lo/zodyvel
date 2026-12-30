// Çember menünün veri tipleri. Bu klasör hiçbir uygulamadan bir şey içe aktarmaz: öğeleri ve "seçildi" işlevini
// dışarıdan alır.

export type RingThemeId = 'kara' | 'piksel';

/** Simgenin köşesindeki durum noktası: karar bekliyor, çalışıyor, yeni istek bekliyor, bitti, hata. */
export type RingStatus = 'wait' | 'work' | 'rest' | 'done' | 'error';

export interface RingItem {
  id: string;
  name: string;
  /** Ortada, adın altında yazan kısa not. */
  note: string;
  /** icons.ts'teki ad; bilinmeyen ad dosya simgesi olur. */
  icon: string;
  /** Öğenin rengi (#rrggbb). */
  color: string;
  /** Uygulama simgesinin zemini (#rrggbb); yoksa simge düz çizgidir. */
  tile?: string | null;
  /** Uygulamanın kendi simgesi (data:image); yoksa çizim gösterilir. */
  image?: string | null;
  status?: RingStatus | null;
  /** Durum noktasının içinde yazan sayı. */
  badge?: number | null;
  /** Varsa öğe bir kategoridir; boş kategori ikinci halkayı açmaz, notu ortada yazar. */
  items?: RingItem[] | null;
  /** Düzenleyicide: `ghost` sürüklenen öğenin bırakılacağı yer, `dim` menüde şu an görünmeyen öğe. */
  mark?: 'ghost' | 'dim' | null;
  /** İçi boş görünse de kategori oku çizilir. */
  more?: boolean;
}

/** Çizimin gördüğü durum: menüde `RingState`, ayarlarda düzenleyici verir. */
export interface RingView {
  items: readonly RingItem[];
  open: boolean;
  /** Açılış hareketi bitti. */
  ready: boolean;
  /** Seçili dilim, açık kategori ve onun seçili alt öğesi; yoksa -1. */
  sel: number;
  sub: number;
  subSel: number;
  /** Ortada yazan öğe. */
  current: Pick<RingItem, 'name' | 'note'> | null;
  message: string | null;
}
