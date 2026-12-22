// Yapılacaklar listesi (Z6, S3 kararı): tek liste, her işte isteğe bağlı proje etiketi (git deposu adı),
// etikete göre süzme. Saf fonksiyonlar (testli); veri Rust'ta (today.rs, diskte DPAPI ile şifreli).
import type { Todo } from './types';

/** Süzgeç: 'all' hepsi, '' etiketsizler, diğer metin o etiket. */
export type TodoFilter = string;
export const ALL: TodoFilter = 'all';

/** Etiket en çok bu kadar karakter (Rust TAG_MAX). */
export const TAG_MAX = 40;

const same = (a: string, b: string) => a.toLocaleLowerCase('tr') === b.toLocaleLowerCase('tr');

/** Listedeki etiketler (ilk görülen yazımla, alfabetik) ve öneriler (ör. AI oturumlarının proje adları). */
export function tagsOf(todos: readonly Todo[], suggestions: readonly string[] = []): string[] {
  const out: string[] = [];
  for (const raw of [...todos.map(t => t.tag), ...suggestions]) {
    const tag = cleanTag(raw);
    if (tag && !out.some(x => same(x, tag))) out.push(tag);
  }
  return out.sort((a, b) => a.localeCompare(b, 'tr'));
}

export function cleanTag(raw: string | undefined | null): string {
  return (raw ?? '').trim().replace(/^#+/, '').trim().slice(0, TAG_MAX).trim();
}

export function matches(todo: Todo, filter: TodoFilter): boolean {
  if (filter === ALL) return true;
  return filter === '' ? !todo.tag : same(todo.tag ?? '', filter);
}

/** Süzgeçteki işler: açıklar önce (eklenme sırasıyla), bitenler sonda. */
export function visibleTodos(todos: readonly Todo[], filter: TodoFilter): Todo[] {
  const list = todos.filter(t => matches(t, filter));
  return [...list.filter(t => !t.done), ...list.filter(t => t.done)];
}

/** Etiket başına açık iş sayısı (süzgeç düğmelerinde). */
export function openCount(todos: readonly Todo[], filter: TodoFilter): number {
  return todos.filter(t => !t.done && matches(t, filter)).length;
}

/** Yazma kutusundaki "#etiket": metinden çıkarılır, etiket olur ("Testleri yaz #Zodyvels"). Etiket yoksa
 *  `fallback` (açık süzgeç) kullanılır. */
export function splitTag(raw: string, fallback = ''): { text: string; tag: string } {
  let tag = '';
  const text = raw
    .replace(/(^|\s)#([^\s#]+)/gu, (_m, lead: string, name: string) => {
      if (!tag) tag = cleanTag(name);
      return lead;
    })
    .replace(/\s+/g, ' ')
    .trim();
  return { text, tag: tag || cleanTag(fallback) };
}
