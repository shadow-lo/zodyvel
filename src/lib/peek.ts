// "Peek" ara durumu ve karşılama. Şeride gelince ada doğrudan mini açılmaz: önce maskot şeridin
// altından kafasını çıkarır (ilk gelişte el sallar), fare kalırsa kısa süre sonra mini açılır, tıklayınca
// hemen açılır, fare giderse geri saklanır. Uygulama açılırken kısa bir selam; ilk açılışta tanıtım turu.
// "Tıklayınca aç" kipinde (reveal: click) peek kendiliğinden mini açmaz: Zody tıklanana kadar bekler.
// Saf fonksiyonlar: zamanlama kararları burada, çizim parts/Peek.svelte ve parts/Welcome.svelte'de.

import type { Size } from '../island/levels';
import type { SetupRow, ZodyMood } from './types';

/** Peek sırasında adanın boyu: maskot ve kısa bir "Selam!" sığar. */
export const PEEK: Size = { w: 172, h: 44 };
/** Açılış selamı yanında tek bilgiyle (K2): "Günaydın · 15:00 Toplantı". */
export const HELLO_WIDE: Size = { w: 300, h: 44 };

/** El sallayan peek'te mini açılmadan önceki bekleme (selam bitmeden açılmasın). */
export const PEEK_WAVE_MS = 700;
/** Yakın zamanda selam verdiyse yalnız kafa görünür, mini çabuk açılır. */
export const PEEK_SHORT_MS = 200;
/** El sallama bu kadar süre içinde bir kez (her üzerine gelişte selam bıkkınlık verir). */
export const WAVE_COOLDOWN_MS = 5 * 60_000;
/** Açılış selamının ekranda kalma süresi. */
export const HELLO_MS = 2200;

export interface PeekInput {
  /** Ayar: üzerine gelince önce selam. */
  enabled: boolean;
  /** Ayar: ada yalnız tıklayınca açılır; peek her zaman görünür, kendiliğinden mini açılmaz. */
  click: boolean;
  reduceMotion: boolean;
  /** Şerit bir bildirime dönüşmüşse (onay, bitti…) peek yok: üzerine gelince ilgili bölüm açılır. */
  notice: boolean;
  /** Son el sallama anı (ms); hiç olmadıysa null. */
  lastWaveAt: number | null;
  now: number;
}

/** `holdMs`: mini bu kadar sonra açılır; null: tıklanana kadar açılmaz. */
export type PeekPlan = { peek: false } | { peek: true; wave: boolean; holdMs: number | null };

export function peekPlan(input: PeekInput): PeekPlan {
  // Bildirim varken şeridin kendisi tıklanabilir haberdir; peek ona yer açmaz.
  if (input.notice) return { peek: false };
  // Tıklama kipinde tıklanacak bir şey gerekir: selam ayarı ya da hareketi azalt ne olursa olsun Zody çıkar.
  if (!input.click && (!input.enabled || input.reduceMotion)) return { peek: false };
  const wave = !input.reduceMotion && (input.lastWaveAt === null || input.now - input.lastWaveAt >= WAVE_COOLDOWN_MS);
  if (input.click) return { peek: true, wave, holdMs: null };
  return { peek: true, wave, holdMs: wave ? PEEK_WAVE_MS : PEEK_SHORT_MS };
}

/** `winter`: güncelleyene bir kez sorulan kış daveti (lib/winter.ts). `tree`: 25 ve 26 Aralık'ın Noel ağacı (lib/tree.ts). `wake`: Kokpit'in uyanışı (K5): hap büyür, gözler açılır, "Kurulum için tıkla"; kurulum listesi zorla açılmaz. */
export type Greeting = 'tour' | 'hello' | 'wake' | 'oobe' | 'tree' | 'winter';

/**
 * Uygulama açılınca: ilk kez (ya da tur ayarlardan yeniden istendiyse) tanıtım turu; sonra kısa selam.
 * Kokpit temasında ilk açılış uyanışla başlar (K5): tur ancak hapa tıklanınca açılır. Zody ve Saat bugünkü
 * gibi doğrudan üç adımlı tur. (Görünüm sorusu K2 ile kalktı: tek görünüm var.)
 */
export function startupGreeting(island: { welcomed: boolean; greet: boolean; reduceMotion: boolean }, cockpit = false): Greeting | null {
  if (!island.welcomed) return cockpit ? 'wake' : 'oobe';
  return island.greet && !island.reduceMotion ? 'hello' : null;
}

/** İlk karşılaşma (OOBE "Hello"): hap bu boya büyür, dillerde "Hello" bir kez döner, sonra "Başla" daveti kalır. */
export const OOBE_SIZE: Size = { w: 320, h: 44 };
/** Her selamın ekranda kaldığı süre; son selamdan sonra davet kalıcı durur. */
export const OOBE_STEP_MS = 650;
/** Sırayla gösterilen selamlar (ilk "Hello", sonuncusu Türkçe: davetle birlikte kalır). */
export const OOBE_WORDS: readonly string[] = ['Hello', 'Hallo', 'Bonjour', 'Hola', 'Ciao', 'こんにちは', 'Merhaba'];

/** Uyanışın ilk hâli ("Merhaba!"): hap küçükten bu boya büyür, gözler açılır. */
export const WAKE_HI: Size = { w: 200, h: 44 };
/** Uyanışın kalıcı hâli: "Kurulum için tıkla · 1 dakika" (tıklanana kadar durur, kıpırdamaz). */
export const WAKE_ASK: Size = { w: 340, h: 44 };
/** "Merhaba!"nın ekranda kalma süresi; sonra davet. Hareket azaltılmışsa doğrudan davet. */
export const WAKE_HI_MS = 1600;
/** Kokpit kurulum listesi (design/karsilama-calisma-alani.html sahne 2): adanın içinde, pencereye sığan en büyük boy. */
export const SETUP_LIST: Size = { w: 720, h: 420 };

/** Kurulum listesinin dört satırı; gösterim sırası da bu (yapılış sırası serbest). Rust settings.rs SETUP_ROWS. */
export const SETUP_ROWS: readonly SetupRow[] = ['name', 'agents', 'practice', 'reveal'];

export interface SetupState {
  done: Record<SetupRow, boolean>;
  count: number;
  /** Kalan satır yoksa true. */
  complete: boolean;
  /** Açılınca ilk açık duracak satır: bitmemiş ilk satır; hepsi bittiyse null. */
  first: SetupRow | null;
}

/**
 * Kurulum listesinin durumu. Satır, kayıtlı listede varsa biter; ad yazılmışsa ya da bir ajan zaten bağlıysa o
 * satır da bitmiş sayılır (Ayarlar'dan yapılan iş listede tekrar istenmez).
 */
export function setupState(input: { rows: readonly string[]; name: string; linked: boolean }): SetupState {
  const done = Object.fromEntries(SETUP_ROWS.map(r => [r, input.rows.includes(r)])) as Record<SetupRow, boolean>;
  if (input.name.trim()) done.name = true;
  if (input.linked) done.agents = true;
  const count = SETUP_ROWS.filter(r => done[r]).length;
  return { done, count, complete: count === SETUP_ROWS.length, first: SETUP_ROWS.find(r => !done[r]) ?? null };
}

/** Satır bitti: kayıtlı listeye ekler (zaten varsa aynı dizi). */
export function markSetup(rows: readonly SetupRow[], row: SetupRow): SetupRow[] {
  return rows.includes(row) ? [...rows] : [...rows, row];
}

/** Hapta mor nokta: kurulum listesi açılıp yarıda kaldıysa ve hâlâ kalan satır varsa (yalnız Kokpit). */
export function setupDot(input: { pending: boolean; complete: boolean; cockpit: boolean }): boolean {
  return input.cockpit && input.pending && !input.complete;
}

/** Ajan adımının başlığı: kaç ajan bulundu (ayar klasörü var ya da zaten bağlı). */
export function agentsTitle(found: number): string {
  if (found === 0) return 'Henüz ajan bulamadım.';
  return found === 1 ? 'Bilgisayarında bir ajan buldum.' : `Bilgisayarında ${found} ajan buldum.`;
}

/**
 * Kokpit'in her gün selamı (K5): bugün daha gösterilmediyse true. `greetDay` Rust'ta saklanan son gün
 * ("2026-12-05"), `today` yerel gün (agenda.ts isoDay).
 */
export function dailyGreetingDue(greetDay: string, today: string): boolean {
  return greetDay !== today;
}

/** Günün saatine göre selam (K2 açılış selamı). */
export function greetWord(hour: number): string {
  if (hour >= 5 && hour < 11) return 'Günaydın';
  if (hour >= 11 && hour < 17) return 'İyi günler';
  if (hour >= 17 && hour < 22) return 'İyi akşamlar';
  return 'İyi geceler';
}

/**
 * Açılış selamının yanındaki en önemli tek bilgi (K2): onay bekliyorsa o, yoksa bugünkü sıradaki plan
 * ("15:00 Toplantı"); ikisi de yoksa null (yalnız selam).
 */
export function helloInfo(input: { approvals: number; next: { time: string; title: string } | null }): string | null {
  if (input.approvals > 0) return input.approvals === 1 ? 'Bir onay bekliyor' : `${input.approvals} onay bekliyor`;
  if (input.next) return `${input.next.time} ${input.next.title}`.trim();
  return null;
}

export interface TourStep {
  /** Küçük üst satır (Tanışalım · Açmak · Karar vermek). */
  eyebrow: string;
  title: string;
  text: string;
  /** Zody'nin bu adımdaki ruh hâli. */
  mood: ZodyMood;
  /** Anlatılan şey bir durum rengiyse (onay: sarı) renk alanı o renkte; değilse renk yok. */
  field: 'approval' | null;
}

/**
 * Tanıtım turu (Sade B K2, design/sade-B-ust-cubuk-karsilama.html): mini adanın sahne düzeninde üç kısa adım
 * (Tanış · Aç · Karar ver). Kısayollar kullanıcının ayarlarından gelir (boşsa o cümle atlanır). Eski
 * "Küçük yardımcılar" ve "Hazırız" adımları kalktı: tur kısa, ayrıntı Ayarlar'da.
 */
/** `flat`: Sekmeler teması (mini yok, panel doğrudan açılır; sabitlenenler çubuğun sağında). */
export function tourSteps(keys: { toggle: string; approve: string; deny: string }, flat = false): TourStep[] {
  const decide =
    keys.approve && keys.deny
      ? ` ${keys.approve} onaylar, ${keys.deny} reddeder.`
      : keys.approve
        ? ` ${keys.approve} onaylar.`
        : '';
  const toggle = keys.toggle ? ` ${keys.toggle} açıp kapatır.` : '';
  return [
    {
      eyebrow: 'Tanışalım',
      title: 'Selam, ben Zody',
      text: 'Ekranının üstündeki şeritte yaşıyorum. AI ajanlarını, müziği ve gününü buradan izleriz.',
      mood: 'done',
      field: null,
    },
    {
      eyebrow: 'Açmak',
      title: 'Üzerime gel',
      text: flat
        ? `Panel açılır. Üstteki simgeler sekmeler, tekerlek de geçirir; sabitlediğin uygulamalar sağda.${toggle}`
        : `Küçük görünüm açılır. Ortaya tıkla ya da tekerleği çevir: ayrıntı.${toggle}`,
      mood: 'idle',
      field: null,
    },
    {
      eyebrow: 'Karar vermek',
      title: 'Onaylar şeritte',
      text: `Claude Code ya da Codex izin isteyince şerit sararır.${decide}`,
      mood: 'attention',
      field: 'approval',
    },
  ];
}
