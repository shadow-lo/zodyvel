// Dock panellerinin ve pencere önizlemesinin görünümü: Dock ile aynı kural (Ayarlar › Dock › Tema: adayla aynı, sade,
// Piksel). Temayı köke yazar, simgeler için Piksel bağlamını kurar, zemin resimlerini renk başına bir kez çizer.
// Bileşen başlatılırken çağrılmalı; ayarları çağıran verir (`settings`).
import { onMount } from 'svelte';
import { call, on } from '../lib/ipc';
import { pixelToneById } from '../lib/pixel';
import { providePixel } from '../lib/pixel-look';
import { applyTheme } from '../lib/theme';
import type { Settings } from '../lib/types';
import { paintCorner } from './flyout/pixel-panel';
import { panelLookOf, type PanelLook } from './panel-kind';
import { dockLook, TILE_SNOW, type DockTheme } from './pixel-dock';

type State = { prefs?: { theme?: DockTheme; panel?: string } };

export function panelLook() {
  let appearance = $state.raw<Settings['appearance'] | null>(null);
  // null: Dock'un seçimi henüz okunmadı; tema o gelince yazılır (panel bir an başka renkte görünmesin).
  let theme = $state<DockTheme | null>(null);
  /** Karo panellerinin görünümü (Ayarlar › Dock › Widget panelleri). */
  let panel = $state<PanelLook>(panelLookOf(undefined));
  const look = $derived(appearance && theme ? dockLook(theme, appearance.layout) : null);
  const pixel = $derived(look?.pixel ?? false);
  const tone = $derived(pixelToneById(appearance?.pixelTone));
  const snowy = $derived(pixel && tone.effect === 'snow');
  let end = $state<string | null>(null);
  let start = $state<string | null>(null);

  providePixel({
    get on() { return pixel; },
    get tone() { return tone; },
  });
  $effect(() => {
    if (appearance && look) applyTheme(appearance.theme, appearance.surface, look.layout, appearance.pixelTone);
  });
  $effect(() => {
    if (!pixel) return;
    const stops = [paintCorner(tone, 'end', url => (end = url)), paintCorner(tone, 'start', url => (start = url))];
    return () => stops.forEach(stop => stop());
  });
  const read = (s: State | undefined) => {
    theme = s?.prefs?.theme ?? 'same';
    panel = panelLookOf(s?.prefs?.panel);
  };
  onMount(() => {
    void call<State>('dock_get').then(read);
    return on<State>('dock://state', read);
  });

  return {
    settings: (s: Settings) => void (appearance = s.appearance),
    get pixel() { return pixel; },
    get cards() { return panel === 'cards'; },
    /** Kökün sınıfları: renkler ve karolar pixel-dock.css'ten, panelin kendisi pixel-panel.css'ten. */
    get class() { return pixel ? `dk pixel pop${snowy ? ' snowy' : ''}${tone.colorTabs ? ' colors' : ''}` : ''; },
    get tone() { return pixel ? tone.id : undefined; },
    get style() {
      if (!pixel) return '';
      const vars = [end && `--px-end:${end}`, start && `--px-start:${start}`, snowy && `--px-cap-l:${TILE_SNOW[0]};--px-cap-r:${TILE_SNOW[1]}`];
      return vars.filter(Boolean).join(';');
    },
  };
}
