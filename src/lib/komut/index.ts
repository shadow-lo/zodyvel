// Seçili dilin komut dosyası. Yalnız o dilinki yüklenir; dosyası olmayan dil İngilizce komutları kullanır.
// Yeni dil: bu klasöre iki harfli `<dil>.ts` (varsayılan dışa aktarım `Grammar`), tests/komut.test.ts'e cümleler.

import { lang } from '../i18n';
import type { Grammar } from './tur';

const files = import.meta.glob<Grammar>('./??.ts', { import: 'default' });

export const grammar: Grammar = await (files[`./${lang}.ts`] ?? files['./en.ts']!)();
