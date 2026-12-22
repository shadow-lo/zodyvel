// Z8: Zody'nin sesi. Bildirim başlıkları kısa, "ben" dilinde, arkadaşça cümleler; olgu (araç · proje · süre)
// alt satırda kalır. Aynı olayda aynı cümle (anahtardan seçilir, yeniden çizimde değişmez); kötü haber yumuşak
// ama net. Metinler yerel ve sabit: ağ ya da dil modeli yok.

/** Anahtardan kararlı seçim (FNV-1a). */
export function pick(key: string, pool: readonly string[]): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < key.length; i++) h = Math.imul(h ^ key.charCodeAt(i), 0x01000193);
  return pool[(h >>> 0) % pool.length] ?? pool[0] ?? '';
}

export const TONE = {
  permission: ['Bir onayına ihtiyacım var', 'Devam etmem için onayın lazım', 'Şuna bir bakar mısın? 👀'],
  question: ['Sana bir sorum var', 'Bir şeyi netleştirelim mi?', 'Senden küçük bir cevap lazım'],
  plan: ['Planım hazır, göz atar mısın?', 'Bir plan çıkardım, ne dersin?'],
  done: ['Bitti! 🎉', 'Tamamdır, iş bitti ✨', 'Hazır, bakmaya değer 👌', 'Bitirdim, sıra sende'],
  error: ['Bir sorun çıktı, bakman gerek', 'Takıldım, bir göz atar mısın?', 'Bu tur hatayla bitti'],
  held: ['Bitti, sonucu senin onayını bekliyor', 'Hazır, uygulamadan önce bir bak'],
} as const;

/** Uzun bekleyen istek. */
export function lateLine(minutes: number, question: boolean): string {
  return question ? `${minutes} dk oldu, cevabını bekliyorum` : `${minutes} dk oldu, hâlâ onayını bekliyorum`;
}

/** L1: limit yenilenince kendiliğinden devam. */
export const RESUMED = 'Limitin yenilendi, yarım kalan işe devam ettirdim 💪';
