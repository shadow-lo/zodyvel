// "Zody'ye sor" çubuğunun adadaki ucu (island/main.ts yalnız özellik açıkken yükler). Çubuktan gelen metin mevcut
// Zody sohbet yoluna (chat.svelte say) gider: kurallar (sayaç, yapılacak, müzik…) AI'sız, anlaşılmayan cümle Zody
// asistanına. Cevaplar çubuk açık kaldıkça olduğu gibi çubuğa yansıtılır; kart kararları yine `decide`den geçer.
// Metin hiçbir yere yazılmaz: sohbet geçmişi zaten yalnız bellekte.
import { emitTo } from '@tauri-apps/api/event';
import { askSnap, type AskSnap } from '../lib/ask';
import { chat, decide, say } from '../lib/chat.svelte';
import { inTauri, on } from '../lib/ipc';

const NONE = Number.MAX_SAFE_INTEGER;

/** Cevabın gittiği pencere: soruyu soran (çubuk ya da Başlat menüsü). */
let asker: 'ask' | 'start' = 'ask';

function send(snap: AskSnap) {
  if (inTauri) void emitTo(asker, 'ask://reply', snap).catch(() => {});
}

export function startAskLink(): () => void {
  // Bu açılışın ilk mesajı; NONE: çubuk kapalı, hiçbir şey yansıtılmaz.
  let since = $state(NONE);
  const stops = [
    on<{ text: string; fresh: boolean; to?: string }>('ask://say', p => {
      if (typeof p?.text !== 'string' || !p.text.trim()) return;
      asker = p.to === 'start' ? 'start' : 'ask';
      if (chat.busy) {
        send({ busy: false, items: [{ id: -1, me: false, text: 'Zody şu an başka bir soruyla meşgul; birazdan tekrar dene.', tone: 'warn', more: false }] });
        return;
      }
      if (p.fresh || since === NONE) since = (chat.messages.at(-1)?.id ?? 0) + 1;
      void say(p.text);
    }),
    on<{ card: number; allow: boolean }>('ask://decide', p => {
      const m = chat.messages.find(x => x.id >= since && x.card?.id === p?.card);
      if (m?.card) void decide(m.card, p.allow === true);
    }),
    on('ask://end', () => (since = NONE)),
  ];
  const stopFx = $effect.root(() => {
    $effect(() => {
      if (since === NONE) return;
      send(askSnap(chat.messages, since, chat.busy));
    });
  });
  return () => {
    stops.forEach(stop => stop());
    stopFx();
  };
}
