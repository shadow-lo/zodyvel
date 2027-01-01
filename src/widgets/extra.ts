// W6: GitHub nöbeti ve Hava durumu widget'larının saf görünüm kuralları (yalnız dil içe aktarılır: testlenir).
// Veri Rust'tan gelir: nöbetin bildiği (jobs/nobet.rs `NobetView`) ve Open-Meteo yanıtından süzülen
// (weather.rs `WeatherView`). Burada yalnız metin ve sıralama kararı var.
import { lang, t } from '../lib/i18n';

/** Rust `NobetView` (camelCase). Hepsi nöbetin zaten bildiği şeyler; widget yeni ağ isteği atmaz. */
export interface NobetData {
  /** Nöbet açık mı (Zody sohbeti + GitHub okuma + "kendiliğinden kontrol"). */
  on: boolean;
  /** Nöbet en az bir kez baktı mı (hafıza dosyası var). */
  looked: boolean;
  /** Son bakıştan bugüne gün (0 = bugün). `looked` değilse anlamsız. */
  daysAgo: number;
  /** Ana dalında CI'ı kırmızı depolar (en çok 3 ad) ve toplam sayı. */
  ciRed: string[];
  ciRedCount: number;
  /** Bekleyen inceleme isteği sayısı. */
  reviews: number;
  /** Bu oturumda bulunanlar (uygulama açıkken bakıldıysa; yoksa 0). */
  newForks: number;
  pushedForks: number;
  newIssues: number;
  newPulls: number;
  local: number;
}

export type GithubTone = 'ok' | 'warn' | 'bad' | 'idle';

export interface GithubRow {
  key: string;
  tone: GithubTone;
  text: string;
  /** Alt satır (depo adları). */
  sub?: string;
  /** Küçük karttaki iki kısa satır: "2 inceleme" / "bekliyor". */
  short: string;
  tail: string;
}

export interface GithubWidget {
  /** Boşsa "her şey sakin" satırı gösterilir. */
  rows: GithubRow[];
  /** Başlıktaki kısa özet ("CI kırık", "Sakin"). */
  badge: string;
  tone: GithubTone;
  /** Altta gri not: son bakış zamanı ya da nöbet kapalı açıklaması. */
  note: string;
}

/** "owner/repo" → "repo" (satıra sığsın). */
export const repoShort = (full: string): string => full.split('/').pop() || full;

export function lookedLabel(daysAgo: number): string {
  if (daysAgo <= 0) return 'Bugün bakıldı';
  if (daysAgo === 1) return 'Dün bakıldı';
  return `${daysAgo} gün önce bakıldı`;
}

/** Nöbet kapalıysa null değil, açıklayıcı bir görünüm döner (widget boş kalmasın). */
export function githubWidget(d: NobetData | null): GithubWidget {
  if (!d) return { rows: [], badge: '', tone: 'idle', note: 'Okunuyor…' };
  if (!d.on) {
    return { rows: [], badge: 'Kapalı', tone: 'idle', note: "Zody'nin GitHub nöbeti kapalı. Ayarlar › Zody'nin işleri'nden aç." };
  }
  const rows: GithubRow[] = [];
  if (d.ciRedCount > 0) {
    rows.push({
      key: 'ci',
      tone: 'bad',
      text: d.ciRedCount === 1 ? 'CI kırık' : `${d.ciRedCount} depoda CI kırık`,
      sub: d.ciRed.map(repoShort).join(', ') || undefined,
      short: 'CI kırık',
      tail: d.ciRedCount === 1 ? repoShort(d.ciRed[0] ?? '1 depoda') : `${d.ciRedCount} depoda`,
    });
  }
  if (d.reviews > 0) rows.push({ key: 'review', tone: 'warn', text: `${d.reviews} inceleme bekliyor`, short: `${d.reviews} inceleme`, tail: 'bekliyor' });
  const forks = d.newForks + d.pushedForks;
  if (forks > 0) {
    const parts = [d.newForks > 0 ? `${d.newForks} yeni` : '', d.pushedForks > 0 ? `${d.pushedForks} güncellendi` : ''].filter(Boolean);
    rows.push({ key: 'fork', tone: 'ok', text: `${forks} fork · ${parts.join(', ')}`, short: `${forks} fork`, tail: parts.join(', ') });
  }
  const issues = d.newIssues + d.newPulls;
  if (issues > 0) {
    const parts = [d.newIssues > 0 ? `${d.newIssues} issue` : '', d.newPulls > 0 ? `${d.newPulls} PR` : ''].filter(Boolean);
    rows.push({ key: 'issue', tone: 'ok', text: `Yeni: ${parts.join(', ')}`, short: `${issues} yeni konu`, tail: parts.join(', ') });
  }
  if (d.local > 0) rows.push({ key: 'local', tone: 'warn', text: `${d.local} depoda gönderilmemiş iş`, short: 'Yerel iş', tail: `${d.local} depoda` });

  const worst: GithubTone = rows.some(r => r.tone === 'bad') ? 'bad' : rows.some(r => r.tone === 'warn') ? 'warn' : 'ok';
  const badge = !d.looked ? 'Bekliyor' : worst === 'bad' ? 'Dikkat' : rows.length ? `${rows.length} not` : 'Sakin';
  const note = d.looked ? lookedLabel(d.daysAgo) : 'Zody açılıştan kısa süre sonra bakar.';
  return { rows, badge, tone: d.looked ? worst : 'idle', note };
}

/** Rust `WeatherView`. */
export interface WeatherData {
  city: string;
  temp: number;
  feels: number;
  code: number;
  isDay: boolean;
  wind: number;
  min: number;
  max: number;
  /** Bugünün yağış olasılığı (%), yoksa null. */
  rain: number | null;
  days: { min: number; max: number; code: number; weekday: number }[];
  /** Şimdiki saatten başlayan saatlik liste (yerel saat, "2026-12-16T14:00"); yoksa boş. */
  hourly?: { time: string; temp: number; code: number }[];
  /** Verinin alındığı an (ms). */
  at: number;
  /** Son istek başarısızdı; eski değer gösteriliyor. */
  stale: boolean;
}

/** WMO hava kodu → Türkçe kısa ad ve simge. https://open-meteo.com/en/docs (weather_code) */
export function conditionOf(code: number, isDay = true): { label: string; icon: string } {
  if (code === 0) return isDay ? { label: 'Açık', icon: '☀️' } : { label: 'Açık', icon: '🌙' };
  if (code === 1) return isDay ? { label: 'Çoğunlukla açık', icon: '🌤️' } : { label: 'Çoğunlukla açık', icon: '🌙' };
  if (code === 2) return { label: 'Parçalı bulutlu', icon: '⛅' };
  if (code === 3) return { label: t('Kapalı@@hava'), icon: '☁️' };
  if (code === 45 || code === 48) return { label: 'Sisli', icon: '🌫️' };
  if (code >= 51 && code <= 57) return { label: 'Çisenti', icon: '🌦️' };
  if (code >= 61 && code <= 67) return { label: 'Yağmurlu', icon: '🌧️' };
  if (code >= 71 && code <= 77) return { label: 'Karlı', icon: '🌨️' };
  if (code >= 80 && code <= 82) return { label: 'Sağanak', icon: '🌧️' };
  if (code === 85 || code === 86) return { label: 'Kar sağanağı', icon: '🌨️' };
  if (code >= 95 && code <= 99) return { label: 'Gök gürültülü', icon: '⛈️' };
  return { label: 'Bilinmiyor', icon: '·' };
}

/** Saatin bulunma eki (yalnız Türkçede): 22:00'de, 16:00'da, 13:00'te. */
const AT = ['da', 'de', 'de', 'te', 'te', 'te', 'da', 'de', 'de', 'da', 'da', 'de', 'de', 'te', 'te', 'te', 'da', 'de', 'de', 'da', 'de', 'de', 'de', 'te'];
const wet = (code: number) => code >= 51;
const fallName = (code: number) => (code >= 95 ? 'fırtına' : (code >= 71 && code <= 77) || code === 85 || code === 86 ? 'kar' : 'yağmur');

/** Yağışın saati: "22:00'de yağmur", yağıyorsa "15:00'te diniyor". Saatlik veri yoksa boş. */
export function rainLabel(code: number, hourly: readonly { time: string; code: number }[]): string {
  if (hourly.length < 2) return '';
  const next = hourly.slice(1, 13).find(h => wet(h.code) !== wet(code));
  if (!next) return wet(code) ? 'Uzun süre dinmiyor' : '12 saat yağış yok';
  const hour = next.time.slice(11, 16);
  const at = lang === 'tr' ? `${hour}'${AT[Number(hour.slice(0, 2))] ?? 'de'}` : hour;
  return wet(code) ? `${at} diniyor` : `${at} ${fallName(next.code)}`;
}

export interface Sky {
  /** 100×100 kutuda sıcaklık eğrisi; soldan sağa 12 saat, iki yanda pay. Saatlik veri yoksa düz çizgi. */
  line: string;
  /** Yağışlı saatlerin yeri (%, soldan). */
  rain: number[];
  /** Eğrinin başındaki nokta (%, üstten). */
  now: number;
}

/** Eğri kutunun bu iki yüksekliği arasında gezer (%, üstten): üstü yazıya, altı saatlere kalır. */
const HIGH = 50;
const LOW = 64;
/** İlk ve son saat etiketinin ortası (%). */
const SIDE = 8;

/** Hava kartının manzarası. Etiketler 0, 3, 6, 9 ve 12. saatin altına denk gelir. */
export function skyOf(w: Pick<WeatherData, 'temp' | 'hourly'>): Sky {
  const list = (w.hourly ?? []).slice(0, 13);
  if (list.length < 13) return { line: `M0 ${HIGH + 6}L100 ${HIGH + 6}`, rain: [], now: HIGH + 6 };
  const temps = [w.temp, ...list.slice(1).map(h => h.temp)];
  const max = Math.max(...temps);
  const span = Math.max(3, max - Math.min(...temps));
  const x = (i: number) => SIDE + (i * (100 - 2 * SIDE)) / 12;
  const y = (t: number) => HIGH + ((max - t) / span) * (LOW - HIGH);
  const n = (v: number) => Number(v.toFixed(1));
  let line = `M0 ${n(y(temps[0]!))}L${x(0)} ${n(y(temps[0]!))}`;
  for (let i = 1; i < temps.length; i++) {
    const mid = n((x(i - 1) + x(i)) / 2);
    line += `C${mid} ${n(y(temps[i - 1]!))} ${mid} ${n(y(temps[i]!))} ${n(x(i))} ${n(y(temps[i]!))}`;
  }
  return { line: `${line}L100 ${n(y(temps[12]!))}`, rain: list.flatMap((h, i) => (wet(h.code) ? [n(x(i))] : [])), now: n(y(temps[0]!)) };
}

const DAYS = ['Paz', 'Pzt', 'Sal', 'Çar', 'Per', 'Cum', 'Cmt'];
const deg = (n: number) => `${Math.round(n)}°`;

export interface WeatherWidget {
  city: string;
  temp: string;
  icon: string;
  label: string;
  /** "Hissedilen 8° · Rüzgâr 14 km/s" */
  detail: string;
  /** "En az 4° · en çok 11° · Yağış %30" */
  range: string;
  /** Bugünün en düşük/en yüksek değeri: "4° / 11°" */
  today: string;
  /** Bugünün en yükseği: "12°". */
  high: string;
  /** En düşüğü: "5°". */
  low: string;
  /** Şimdi ve üçer saat arayla dört saat; saatlik veri yoksa boş. */
  hours: { label: string; temp: string; code: number; isDay: boolean }[];
  days: { day: string; icon: string; code: number; range: string; min: string; max: string; from: number; to: number }[];
  /** "22:00'de yağmur" ya da boş. */
  rain: string;
  /** Alt satır: "En düşük 5° · Yağış %20". */
  foot: string;
  /** Eski veri uyarısı ya da boş. */
  note: string;
}

/** Hava kartının satırları. Veri yoksa null. */
export function weatherWidget(w: WeatherData | null): WeatherWidget | null {
  if (!w) return null;
  const c = conditionOf(w.code, w.isDay);
  const hourly = w.hourly ?? [];
  // Günlerin çubuğu ortak bir ölçekte: en soğuk günden en sıcağa.
  const near = w.days.slice(0, 3);
  const cold = Math.min(...near.map(d => d.min));
  const scale = 100 / Math.max(1, Math.max(...near.map(d => d.max)) - cold);
  const hours = hourly.length < 13 ? [] : [0, 3, 6, 9, 12].map(i => {
    const h = hourly[i]!;
    const hour = Number(h.time.slice(11, 13));
    return { label: i ? h.time.slice(11, 13) : 'Şimdi', temp: deg(i ? h.temp : w.temp), code: i ? h.code : w.code, isDay: i ? hour >= 7 && hour < 19 : w.isDay };
  });
  return {
    city: w.city,
    temp: deg(w.temp),
    icon: c.icon,
    label: c.label,
    detail: `Hissedilen ${deg(w.feels)} · Rüzgâr ${Math.round(w.wind)} km/s`,
    range: `En az ${deg(w.min)} · en çok ${deg(w.max)}${w.rain != null ? ` · Yağış %${Math.round(w.rain)}` : ''}`,
    today: `${deg(w.min)} / ${deg(w.max)}`,
    high: deg(w.max),
    low: deg(w.min),
    hours,
    foot: `En düşük ${deg(w.min)}${w.rain != null ? ` · Yağış %${Math.round(w.rain)}` : ''}`,
    rain: rainLabel(w.code, hourly),
    days: near.map((d, i) => ({ day: i ? DAYS[((d.weekday % 7) + 7) % 7]! : 'Bugün', icon: conditionOf(d.code).icon, code: d.code, range: `${deg(d.min)} / ${deg(d.max)}`, min: deg(d.min), max: deg(d.max), from: Math.round((d.min - cold) * scale), to: Math.round((d.max - cold) * scale) })),
    note: w.stale ? 'Çevrimdışı: son bilinen değer.' : '',
  };
}

/** Renkli görünümde hava kartının zemin tonu (colors.css): gece, yağışlı ya da gündüz (boş). */
export function weatherTone(w: Pick<WeatherData, 'code' | 'isDay'> | null): '' | 'night' | 'wet' {
  if (!w) return '';
  if (w.code >= 45) return 'wet';
  return w.isDay ? '' : 'night';
}
