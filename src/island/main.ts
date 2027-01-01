import { mount } from 'svelte';
import '../styles/base.css';
import '../styles/pixel.css';
import Island from './Island.svelte';
import { call, on } from '../lib/ipc';
import { watchLang } from '../lib/i18n/watch';
import { watchFade } from '../lib/fade';

watchLang();
watchFade();
mount(Island, { target: document.getElementById('app')! });

// "Zody'ye sor" köprüsü yalnız özellik açıkken yüklenir: kapalıyken kodu inmez, olay dinlemez.
let want = false;
let stop: (() => void) | null = null;
let loading = false;
function gate(wanted: boolean) {
  want = wanted;
  if (want && !stop && !loading) {
    loading = true;
    void import('./ask-link.svelte').then(m => {
      loading = false;
      if (want && !stop) stop = m.startAskLink();
    });
  } else if (!want && stop) {
    stop();
    stop = null;
  }
}
// Köprüyü Başlat menüsündeki "Zody'ye sor" da kullanır.
type Wants = { features: { askBar?: boolean }; start?: { enabled: boolean }; modules?: { noAi?: boolean } };
const wants = (s: Wants | undefined) => !!s && (!!s.features.askBar || (!!s.start?.enabled && !s.modules?.noAi));
void call<Wants>('get_settings').then(s => gate(wants(s)));
on<Wants>('settings://changed', s => gate(wants(s)));
