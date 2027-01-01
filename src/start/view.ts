// Başlat menüsünün açılış bilgisi (src-tauri/src/start: `View`, `Frame`) ve sekmeleri. Saf veri, testli.
import type { Settings } from '../lib/types';
import { feedsOf } from './model';

/** Yerleşim, mantıksal piksel (start/place.rs `Frame`). */
export interface StartView {
  look: 'island' | 'band';
  /** Dock'un üstünde yüzer: dört köşe de yuvarlak. */
  floating: boolean;
  /** Pencerenin kartın çevresindeki saydam payı. */
  head: number;
  side: number;
  foot: number;
  /** Kartın altında Dock'a ayrılan yer (Bant). */
  dock: number;
  /** Dock kullanımda (güç menüsünde "Dock’u kapat" görünür). */
  dockOn: boolean;
  /** Güç menüsünde "Hazırda beklet" var (Dock'un güç paneliyle aynı koşul). */
  hibernate: boolean;
  glass: boolean;
  /** Yeni cam örneği var. */
  shot: boolean;
}

export type StartTab = 'home' | 'apps' | 'files' | 'projects';

export const START_TABS: readonly { id: StartTab; name: string }[] = [
  { id: 'home', name: 'Başlat' },
  { id: 'apps', name: 'Uygulamalar' },
  { id: 'files', name: 'Dosyalar' },
  { id: 'projects', name: 'Projeler' },
];

/** Görünen sekmeler: AI oturumları kapalıysa Projeler yok. */
export function startTabs(settings: Pick<Settings, 'modules' | 'features'> | undefined) {
  const { ai } = feedsOf(settings);
  return START_TABS.filter(t => t.id !== 'projects' || ai);
}

/** Yandaki sekme. Ok tuşları uçlarda sarar, tekerlek durur. */
export function stepTab(tabs: readonly { id: StartTab }[], current: StartTab, dir: 1 | -1, wrap: boolean): StartTab {
  const i = tabs.findIndex(t => t.id === current);
  if (i < 0 || !tabs.length) return tabs[0]?.id ?? 'home';
  const next = i + dir;
  return tabs[wrap ? (next + tabs.length) % tabs.length : Math.min(tabs.length - 1, Math.max(0, next))]!.id;
}

/** Cam örneği: en ve boy (u32, küçük uçlu), sonra RGBA. Boş ya da eksikse null. */
export function readShot(raw: ArrayBuffer | ArrayLike<number> | undefined): { w: number; h: number; rgba: Uint8ClampedArray<ArrayBuffer> } | null {
  if (!raw) return null;
  const bytes = Uint8Array.from(raw instanceof ArrayBuffer ? new Uint8Array(raw) : raw);
  if (bytes.length < 8) return null;
  const head = new DataView(bytes.buffer);
  const [w, h] = [head.getUint32(0, true), head.getUint32(4, true)];
  if (!w || !h || bytes.length !== 8 + w * h * 4) return null;
  return { w, h, rgba: new Uint8ClampedArray(bytes.buffer, 8) };
}

/** Bu haftanın günleri, pazartesiden başlayarak. */
export function week(now: Date): { day: number; today: boolean }[] {
  const monday = now.getDate() - ((now.getDay() + 6) % 7);
  return Array.from({ length: 7 }, (_, i) => {
    const d = new Date(now.getFullYear(), now.getMonth(), monday + i);
    return { day: d.getDate(), today: d.toDateString() === now.toDateString() };
  });
}
