// "Zody'ye sor" çubuğu ile ada arasındaki saf sözleşme. Çubuk penceresi bunu içe aktarır; burada sohbet, mağaza
// ya da IPC yok (çubuğun izin listesi küçük kalsın: scripts/capabilities.mjs içe aktarılan dosyalara bakar).

export type AskTone = 'ok' | 'info' | 'warn' | 'error';

export interface AskCard {
  /** Eylem merkezindeki bekleyen isteğin numarası. */
  id: number;
  summary: string;
  state: 'waiting' | 'allowed' | 'denied' | 'expired' | 'failed';
  note?: string;
}

export interface AskItem {
  id: number;
  me: boolean;
  text: string;
  tone?: AskTone;
  card?: AskCard;
  /** Çubukta çizilemeyen kart (iş başlatma, kaydet, nöbet, öneri): "Adada aç" düğmesi çıkar. */
  more: boolean;
}

export interface AskSnap {
  busy: boolean;
  items: AskItem[];
}

/** Çubukta en çok bu kadar satır (son soru ve cevapları). */
export const ASK_ITEMS = 4;

/** Sohbet mesajının çubuğa gereken kısmı (chat.ts ChatMessage ile uyumlu; tür buraya bağımlılık getirmesin diye ayrı). */
export interface MessageLike {
  id: number;
  from: 'me' | 'zody';
  text: string;
  tone?: AskTone;
  card?: AskCard;
  lines?: string[];
  job?: unknown;
  merge?: unknown;
  save?: unknown;
  todo?: unknown;
  watch?: unknown;
}

/** Bu açılışta (`since` ve sonrası) yazılanlar; yalnız düz metin ve kart özeti çubuğa gider. */
export function askSnap(messages: readonly MessageLike[], since: number, busy: boolean): AskSnap {
  const items = messages
    .filter(m => m.id >= since)
    .slice(-ASK_ITEMS)
    .map(m => {
      const item: AskItem = {
        id: m.id,
        me: m.from === 'me',
        text: m.lines?.length ? [m.text, ...m.lines.map(l => `· ${l}`)].join('\n') : m.text,
        more: !!(m.job || m.merge || m.save || m.todo || m.watch),
      };
      if (m.tone) item.tone = m.tone;
      if (m.card) item.card = { id: m.card.id, summary: m.card.summary, state: m.card.state, ...(m.card.note ? { note: m.card.note } : {}) };
      return item;
    });
  return { busy, items };
}

/** Boş çubukta dokununca yazılan örnekler. */
export const ASK_EXAMPLES = ['12*7+5', '10 dk sayaç', 'Yapılacaklara süt al ekle', 'Bugün ne var?'] as const;

/** Kart durumu yazısı (bekleyen kartta düğmeler çıkar). */
export const ASK_CARD_TEXT: Record<AskCard['state'], string> = {
  waiting: 'Onay gerekir · 2 dk içinde',
  allowed: 'Onaylandı',
  denied: 'Vazgeçildi',
  expired: 'Süresi doldu',
  failed: 'Olmadı',
};
