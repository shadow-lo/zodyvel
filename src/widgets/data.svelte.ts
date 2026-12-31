// Widget penceresinin veri akışı (W3). Yeni yoklama yok: ajan özeti, limitler ve Bugün verisi adaya giden aynı
// olaylardan gelir (Rust yalnız pencere varken widget pencerelerine de yayar). Her widget yalnız kendi akışını
// ister: eklenmemiş widget'ın verisi okunmaz. Saat dakikada bir tikler; boşta başka zamanlayıcı yok.
// Oturum bilgisi taşımayan akışlar data-core.svelte.ts'te; burada oturum özeti, oturuma gitme ve not kalır.
import { call, callOrThrow, on } from '../lib/ipc';
import type { AgentSession } from '../lib/types';
import { openTab, watchLimits, wd } from './data-core.svelte';

export * from './data-core.svelte';

/** Widget'lara giden asgari ajan görüntüsü (Rust `widget_agents`: onay, cevap, dosya içermez). */
interface AgentsView {
  agents: AgentSession[];
  waiting?: boolean;
}

/** AI + limit widget'ı için. */
export function watchAi(): () => void {
  const apply = (s: AgentsView | undefined) => {
    if (!s) return;
    wd.agents = s.agents;
    wd.waiting = s.waiting ?? false;
  };
  let left = 2;
  const read = () => --left || (wd.aiRead = true);
  void call<AgentsView>('widgets_agents').then(s => (apply(s), read()));
  const stops = [on<AgentsView>('agents://summary', apply), watchLimits(read)];
  return () => stops.forEach(stop => stop());
}

/** Oturumun penceresini öne getirir; penceresi bilinmiyorsa adada AI sekmesi açılır. */
export async function openSession(session: string): Promise<void> {
  try {
    await callOrThrow('agents_focus', { session });
  } catch {
    openTab('ai');
  }
}

/** Yazı kutusu: pencere normalde odak almaz, yazarken geçici olarak alır. Kutuya `{...typing}` ile verilir. */
export const typing = {
  onpointerdown: () => void call('widgets_typing', { on: true }),
  onblur: () => void call('widgets_typing', { on: false }),
};

export async function saveNote(text: string): Promise<void> {
  await call('widgets_note', { text });
  // Ayar olayı henüz gelmediyse kart eski metne dönmesin (Rust da kırpar).
  wd.note = text.trim();
}
