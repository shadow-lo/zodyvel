// Köşeler görünümü: üç ayrı parça. Zody ve karolar sol köşede, Başlat'tan güce kadar olanlar sağ köşede, uygulamalar
// ekranın tam ortasında. Yer hesabı saf ve testli (tests/dock-corners.test.ts); parçaları Dock.svelte'teki ızgara
// yerleştirir (`1fr auto 1fr`), burada yalnız karolara kalan yer ve uygulama düğmesinin boyu bulunur.

/** Parçaların ekran kenarına uzaklığı ve aralarındaki en az boşluk (CSS px). */
export const EDGE = 12;
export const APART = 12;
/** Uygulama düğmeleri arasındaki boşluk (`.apps`). */
export const APP_GAP = 2;
/** Uygulamalar ekrana hiçbir dizilişle sığmayınca düğmenin inebileceği en küçük boy. */
export const APP_MIN = 16;

export interface CornersIn {
  screen: number;
  /** Sol parçanın karosuz eni (Zody, iç boşluklar, düzenleme düğmeleri). */
  face: number;
  /** Sağ parçanın eni; hiç daralmaz. */
  system: number;
  /** Orta parçanın iç boşlukları (iki yan toplamı). */
  pad: number;
  /** Uygulama sayısı ve düğmenin boyu. */
  apps: number;
  button: number;
  /** Uygulama yokken orta parçadaki yazının eni. */
  empty?: number;
}
export interface CornersOut {
  /** Uygulama düğmesinin boyu; yer yettikçe `button`. */
  button: number;
  /** Orta parçanın sol kenarı ve eni. */
  left: number;
  width: number;
  /** Karolara (aralarıyla) kalan yer; hiç yoksa 0. */
  room: number;
}

/** Orta parça ortada durur. Karolar onun soluna sığdığı kadar çizilir (tiles.ts `layoutTiles`: önce daralır, sonra
 *  gizlenir); orta parça ancak karosuz sol parçaya ya da sağ parçaya değecekse kayar. İki yanın arasına da sığmıyorsa
 *  uygulama düğmeleri küçülür. */
export function layoutCorners({ screen, face, system, pad, apps, button, empty = 0 }: CornersIn): CornersOut {
  const from = EDGE + face + APART;
  const to = screen - EDGE - system - APART;
  const wide = (b: number) => pad + (apps > 0 ? apps * (b + APP_GAP) - APP_GAP : empty);
  const fits = apps > 0 ? Math.floor((to - from - pad + APP_GAP) / apps) - APP_GAP : button;
  const size = Math.min(button, Math.max(APP_MIN, fits));
  const width = wide(size);
  const left = Math.max(from, Math.min((screen - width) / 2, to - width));
  return { button: size, left, width, room: left - from };
}
