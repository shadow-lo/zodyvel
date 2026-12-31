// Widget'ların konu simgesi: kart başlığı ve Ayarlar'daki ekran modeli aynısını kullanır.
import type { IconName } from '../settings/Icon.svelte';
import type { WidgetId } from './model';

export const WIDGET_ICONS: Record<WidgetId, IconName> = {
  ai: 'spark', limit: 'chart', clock: 'clock', todos: 'plan', music: 'music', timer: 'timer', note: 'note', system: 'chart', github: 'branch', weather: 'sun', calendar: 'today', water: 'drop',
  gauges: 'ring', 'gauge-cpu': 'pc', 'gauge-gpu': 'pc', 'gauge-ram': 'pc', 'gauge-claude1': 'spark', 'gauge-claude2': 'spark', 'gauge-codex': 'spark',
};
