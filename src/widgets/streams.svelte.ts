// Hangi widget'lar çiziliyorsa yalnız onların verisi akar. Masaüstü penceresi, çekmece (ve ileride Dock) aynı işlevi
// kendi listesiyle çağırır; bileşen kurulurken bir kez çağrılmalı ($effect kurar).
import { onMount } from 'svelte';
import { inTauri } from '../lib/ipc';
import { watchAi, watchBase, watchMusic, watchNobet, watchSystem, watchToday, watchWater, watchWeather, wd } from './data.svelte';
import { gaugeInput } from './gauge-data.svelte';
import { needs } from './gauges';
import { WIDGET_IDS, type WidgetId } from './model';

/** Hava yalnız Özellikler'de açılıp şehir seçilince (kapalıyken kart da istek de yok). */
const usable = (id: WidgetId) => id !== 'weather' || (wd.weatherOn && wd.weatherCity !== '');

/** Kullanıcının masaüstü ya da çekmece listesi. */
export function shownWidgets(where: 'desktop' | 'drawer' = 'desktop'): readonly WidgetId[] {
  return ((where === 'drawer' ? wd.drawerList : wd.list) ?? []).filter(usable);
}

/** Düzenlerken eklenebilecekler: listede olmayanlar. */
export function missingWidgets(list: readonly WidgetId[] | null): readonly WidgetId[] {
  return WIDGET_IDS.filter(id => usable(id) && !list?.includes(id));
}

export function useStreams(ids: () => readonly WidgetId[], themed = true): void {
  const any = (...wanted: WidgetId[]) => wanted.some(id => ids().includes(id));
  // Göstergeler yalnız görünen halkalarının verisini ister.
  const rings = $derived(needs(ids(), gaugeInput()));
  const hasAi = $derived(any('ai', 'limit') || rings.ai);
  // Bugün verisi (ajanda, yapılacaklar, Zodymetre) üç widget'ta ortak; bir kez istenir.
  const hasToday = $derived(any('clock', 'todos', 'timer', 'calendar'));
  const hasMusic = $derived(any('music'));
  const hasSystem = $derived(any('system') || rings.system);
  const hasTemps = $derived(any('system') || rings.temps);
  const hasGithub = $derived(any('github'));
  const hasWater = $derived(any('water'));
  const hasWeather = $derived(any('weather'));

  onMount(() => watchBase(themed));
  // Her akış yalnız widget listede olduğu sürece açıktır; listeden çıkarılınca hemen kapanır.
  $effect(() => (hasAi ? watchAi() : undefined));
  $effect(() => (hasToday ? watchToday() : undefined));
  $effect(() => (hasMusic ? watchMusic() : undefined));
  $effect(() => (hasSystem ? watchSystem(hasTemps) : undefined));
  $effect(() => (hasGithub ? watchNobet() : undefined));
  $effect(() => (hasWater && wd.waterOn ? watchWater() : undefined));
  // Hava: modül ya da şehir değişince eski değer atılır, izleyici yeniden kurulur.
  let city = '';
  $effect(() => {
    if (!hasWeather) return;
    // Yalnız şehir değişince: dock çekilip çıkınca akış yeniden kurulur, sıcaklık her seferinde silinip titremesin.
    if (inTauri && wd.weatherCity !== city) wd.weather = null;
    city = wd.weatherCity;
    return watchWeather();
  });
}
