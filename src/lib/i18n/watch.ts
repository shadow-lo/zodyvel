// Dil ayarı değişince pencereyi yeniler. Her pencerenin girişi (main.ts) bir kez çağırır.
import { call, on } from '../ipc';
import { known, lang, remember } from './index';

function follow(next: string | undefined): void {
  if (next === undefined) return;
  const id = known(next);
  if (id !== lang && remember(id)) location.reload();
}

export function watchLang(): void {
  document.documentElement.lang = lang;
  // Rust dilin son hâlini bilir ("Windows ile aynı" seçiliyken de).
  void call<string>('lang_get').then(follow);
  on<string>('lang://changed', follow);
}
