// Ayar satırlarının tek listesi: sayfalar satırı kimliğiyle çizer (ui/Row.svelte), arama aynı listeyi okur. Yeni ayar:
// ilgili rows/*.ts dosyasına bir satır + sayfasında <Row id="…">. tests/settings-rows.test.ts eksik kalanı yakalar.

import type { Page } from './pages';
import { AI } from './rows/ai';
import { EKRAN } from './rows/ekran';
import { GENEL } from './rows/genel';
import { KONU } from './rows/konu';
import { PARCA } from './rows/parca';

export interface RowDef {
  /** "<sayfa>.<ad>": küçük ASCII harf, rakam ve tire. */
  id: string;
  page: Page;
  title: string;
  /** Adın altındaki tek kısa cümle. */
  text?: string;
  /** Uzun açıklama: "?" düğmesiyle açılır. */
  help?: string;
  /** 0.13.5 ve öncesindeki adları: eski adı yazan da bulsun. */
  was?: readonly string[];
  /** Aramada geçen diğer sözcükler. */
  words?: string;
  /** Sayfanın sonundaki "Diğer ayarlar" altında. */
  more?: boolean;
  /** Bu satır görünmüyorsa aramada yerine vurgulanacak satır: onu açan anahtar. */
  needs?: string;
  /** Yalnız logolu derlemede çizilir. */
  logo?: boolean;
}

export const ROWS: readonly RowDef[] = [...EKRAN, ...PARCA, ...GENEL, ...AI, ...KONU];

const BY_ID = new Map(ROWS.map(r => [r.id, r]));
export const findRow = (id: string): RowDef | undefined => BY_ID.get(id);
export function rowOf(id: string): RowDef {
  const row = BY_ID.get(id);
  if (!row) throw new Error(`rows.ts: satır yok: ${id}`);
  return row;
}
