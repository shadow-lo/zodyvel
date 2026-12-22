import { mount } from 'svelte';
import '../styles/base.css';
import Island from './Island.svelte';
import { call, on } from '../lib/ipc';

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
void call<{ features: { askBar?: boolean } }>('get_settings').then(s => gate(!!s?.features.askBar));
on<{ features: { askBar?: boolean } }>('settings://changed', s => gate(!!s.features.askBar));
