// Widget'lar ve Yan çentik sayfalarının ortak yanı: widget'ların yeri, takılı ekranlar, verisi kapalı olanların nedeni.
import { call, inTauri, on } from '../lib/ipc';
import { data } from '../lib/store.svelte';
import { widgetModules, widgetOn, type Part } from '../lib/parts';
import type { Features } from '../lib/types';
import { ringOf, shut } from '../widgets/gauges';
import { GAUGE_WIDGETS, type WidgetId } from '../widgets/model';
import { second } from '../widgets/rail/ai';
import { railPrefs } from '../widgets/rail/kinds';
import type { MapScreen } from './ScreenMap.svelte';
import { update } from './state.svelte';

export const set = <K extends keyof Features>(key: K, value: Features[K]) => update(s => (s.features[key] = value));

/** Çentik seçilince kenar çentiği de açılır: kapalı kalmışsa widget'lara yalnız kısayolla ulaşılırdı. */
export function settleAt(onDesktop: boolean): Promise<void> {
  return update(s => {
    s.features.widgets = true;
    s.features.widgetsDesktop = onDesktop;
    s.features.widgetsDrawer = !onDesktop;
    if (!onDesktop) s.features.widgetsEdge = true;
  });
}

/** Takılı ekranlar; yalnız `active` iken sorulur ve izlenir. Bileşen kurulurken çağrılır. */
export function watchScreens(active: () => boolean): { readonly list: MapScreen[] } {
  let list = $state.raw<MapScreen[]>([]);
  $effect(() => {
    if (!active()) return;
    if (!inTauri) {
      // Tarayıcı önizlemesi: `?iki` yanına %125 ölçekli ikinci ekranı koyar.
      const one = { id: '1', x: 0, y: 0, w: 1920, h: 1080, scale: 1, primary: true, top: 0, bottom: 1032 };
      list = location.search.includes('iki') ? [one, { id: '2', x: 1920, y: 120, w: 1600, h: 900, scale: 1.25, primary: false, top: 0, bottom: 672 }] : [one];
      return;
    }
    const load = () => void call<MapScreen[]>('widgets_map').then(s => s && (list = s));
    let later: ReturnType<typeof setTimeout> | undefined;
    // Dock açılınca ya da boyu değişince çentiğin alanı da değişir; şeridi yerleşsin diye biraz sonra sorulur.
    const dock = () => {
      clearTimeout(later);
      later = setTimeout(load, 600);
    };
    load();
    const stops = [on('widgets://map', load), on('dock://state', dock)];
    window.addEventListener('focus', load);
    return () => {
      clearTimeout(later);
      stops.forEach(stop => stop());
      window.removeEventListener('focus', load);
    };
  });
  return {
    get list() {
      return list;
    },
  };
}

/** İkinci AI aracı hesabı var mı; yoksa göstergesi önerilmez (eklenmişse listede kalır). */
export const hasSecond = (): boolean => !!second({ prefs: railPrefs(data.settings), accounts: data.limits, agents: [], now: 0 });

/** Widget'ın verisi kapalıysa nedeni. */
export function missingData(): Partial<Record<WidgetId, string>> {
  const f = data.settings.features;
  const has = (id: Part) => widgetOn(data.settings, id);
  return {
    ...(has('weather') && f.weatherCity ? {} : { weather: 'Hava durumu kapalı ya da şehir seçilmedi; görünmez.' }),
    ...(has('music') ? {} : { music: 'Müzik modülü kapalı.' }),
    ...(has('system') ? {} : { system: 'Sistem modülü kapalı.' }),
    ...(has('agents') ? {} : { ai: 'AI modülü kapalı.' }),
    ...(f.planLimit ? {} : { limit: 'Claude limit kartları kapalı; Limit ve kullanım sayfasından açılır.' }),
    ...(has('agenda') ? {} : { calendar: 'Ajanda modülü kapalı; planlar görünmez.' }),
    ...(has('water') ? {} : { water: 'Su ve mola kapalı.' }),
    ...Object.fromEntries(GAUGE_WIDGETS.flatMap(id => {
      const ring = ringOf(id);
      const why = ring && shut(ring, widgetModules(data.settings));
      return why ? [[id, `${why.title}.`]] : [];
    })),
    ...(has('todos') ? {} : { todos: 'Yapılacaklar modülü kapalı.' }),
    ...(has('meters') ? {} : { timer: 'Zodymetre modülü kapalı.' }),
  };
}
