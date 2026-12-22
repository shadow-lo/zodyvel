// Z5 üst bar belleği. Açık ekran her sekme değişiminde yeniden kurulur (Island.svelte {#key}); üst çubuk
// (IconBar) da onunla. Kayan gösterge ve sekme geçiş yönü bir sonraki kuruluşa buradan taşınır. Düz nesne,
// $state değil: okumak ya da yazmak yeniden çizim tetiklemez.
import { hub, hubOn } from '../lib/sources.svelte';
import { data } from '../lib/store.svelte';
import type { GroupId, Reach, Sub } from '../lib/groups';
import type { Tab } from '../lib/tabs';

export const bar = {
  /** Her grupta son açılan alt sayfa (bu oturum boyunca). */
  last: {} as Partial<Record<GroupId, Sub>>,
  /** Göstergenin son yeri (px, çubuğun solundan) ve genişliği; yeni çubuk buradan kayarak başlar. */
  ind: null as { x: number; w: number } | null,
  /** Son sekme geçişinin yönü (1 sağa, -1 sola); yeni ekran bir kez okur ve sıfırlar. */
  dir: 0 as -1 | 0 | 1,
};

/** Yeni ekran kurulurken geçiş yönünü alır (bir kez). */
export function takeDir(): -1 | 0 | 1 {
  const d = bar.dir;
  bar.dir = 0;
  return d;
}

/** Üst çubukta görünenler: kapalı modülün sekmesi `tabs`'ta zaten yok. */
export function barReach(tabs: readonly Tab[], write: boolean): Reach {
  return {
    tabs,
    github: hubOn() && data.settings.features.sourceGithub,
    write,
    layout: data.settings.appearance.layout,
  };
}

/** Göstergenin taban genişliği: scaleX bununla oranlanır (köşe yuvarlaklığı en az bozulsun diye tipik sekme kadar). */
export const IND_BASE = 72;

// GitHub ayrıntısı AI sekmesinde çizilir; `hub` burada yalnız çubuğun konumunu bulmak için okunur.
export const barSource = (tab: Tab): string | null => (tab === 'music' ? null : hub.detail);
