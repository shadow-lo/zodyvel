// "Dünden kalan" (md/karsilama-liste-devir.md §3): biten ya da hataya düşen son turların küçük kalıcı kaydı. Kayıt
// Rust'ta (src-tauri/src/agents/recall.rs, `%LOCALAPPDATA%\Zodyvel\recall.json`); burada yalnız gösterilecek kopya
// ve yazma çağrısı var. Yazılan: oturumun adı ve klasörü, son sözün ilk 160 karakteri, durum, zaman. Komut, adım
// metni, fark ve dosya içeriği hiç gönderilmez. AI modülü ya da "Dünden kalanı hatırla" kapalıyken ne yazılır ne
// okunur. Boş Kokpit en son kaydı "Dünden kalan" kartında gösterir.

import { firstWords, type DoneEntry } from './cockpit';
import { call, inTauri } from './ipc';
import { data } from './store.svelte';
import type { AgentSession, Recall } from './types';

/** Rust ile aynı sınırlar (recall.rs MAX_TEXT, MAX_ENTRIES). */
export const RECALL_TEXT = 160;
export const RECALL_MAX = 20;

export const recall = $state({ list: [] as Recall[] });

export const recallOn = () => data.settings.modules.agents && data.settings.features.recall;

/** Gelenler kaydına yeni düşen turlardan kalıcı kayıt girdileri (yalnız bitti/hata; komut ya da adım metni yok). */
export function recallEntries(fresh: readonly DoneEntry[], agents: readonly Pick<AgentSession, 'id' | 'folder' | 'lastReply'>[]): Recall[] {
  return fresh.flatMap(e => {
    if ((e.kind !== 'done' && e.kind !== 'error') || !e.session) return [];
    const agent = agents.find(a => a.id === e.session);
    const text = firstWords(agent?.lastReply ?? null, RECALL_TEXT) || (e.kind === 'error' ? 'Hata verdi' : 'Turu bitirdi');
    return [{ session: e.session, name: e.name, folder: agent?.folder ?? '', text, status: e.kind, at: e.at }];
  });
}

/** Oturum başına en yenisi, en yeniden eskiye, en çok RECALL_MAX (Rust prune ile aynı kural, yaş hariç). */
export function mergeRecall(list: readonly Recall[], add: readonly Recall[]): Recall[] {
  const seen = new Set<string>();
  return [...add, ...list]
    .sort((a, b) => b.at - a.at)
    .filter(r => !seen.has(r.session) && (seen.add(r.session), true))
    .slice(0, RECALL_MAX);
}

/** Kokpit açılınca bir kez: kaydı okur (izin yoksa boş). Tarayıcı önizlemesinde örnek kayıt. */
export async function loadRecall(): Promise<void> {
  if (!recallOn()) {
    recall.list = [];
    return;
  }
  if (!inTauri) {
    const yesterday = new Date();
    yesterday.setDate(yesterday.getDate() - 1);
    yesterday.setHours(22, 10, 0, 0);
    recall.list = [{ session: 'claude:demo', name: 'zodyvels · Claude', folder: 'C:\\work\\zodyvels', text: 'Welcome testleri kaldı, yarın devam.', status: 'done', at: yesterday.getTime() }];
    return;
  }
  recall.list = (await call<Recall[]>('recall_list')) ?? [];
}

/** Yeni biten turları kaydeder (Island.svelte trackDone etkisi). */
export function rememberDone(fresh: readonly DoneEntry[], agents: readonly AgentSession[]): void {
  if (!fresh.length || !recallOn()) return;
  const entries = recallEntries(fresh, agents);
  if (!entries.length) return;
  recall.list = mergeRecall(recall.list, entries);
  if (inTauri) for (const entry of entries) void call('recall_put', { entry });
}

/** Anahtar kapandı: gösterilen kopya da düşer (dosyayı Rust siler). */
export function clearRecall(): void {
  recall.list = [];
}
