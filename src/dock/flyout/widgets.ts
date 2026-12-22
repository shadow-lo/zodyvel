// Dock panel widget'larının saf yardımcıları (hava kartı, bildirim listesi, mikser). Testleri tests/dock-widgets.test.ts.

export type Hour = { time: string; temp: number; code: number };
export type Weather = {
  temp: number;
  code: number;
  text: string;
  isDay: boolean;
  todayMax: number | null;
  todayMin: number | null;
  hourly: Hour[];
};
export type WeatherCard = { city: string; region: string; weather: Weather; fetchedAt: number; stale: boolean };
export type WeatherReply = { configured: boolean; card: WeatherCard | null };

export type Notif = { id: number; app: string; aumid: string; title: string; body: string; at: number };
export type Access = 'allowed' | 'denied' | 'unspecified';

export type AppSession = { pid: number; exe: string | null; name: string; level: number; muted: boolean; active: boolean; system: boolean };
export type Mixer = { system: AppSession | null; apps: AppSession[] };

/** Durum simgesi türü (inline SVG seçer). */
export type WxKind = 'sun' | 'moon' | 'part-day' | 'part-night' | 'cloud' | 'fog' | 'rain' | 'snow' | 'storm';

/** WMO hava kodu (Open-Meteo) → simge türü. */
export function wxKind(code: number, isDay: boolean): WxKind {
  if (code <= 1) return isDay ? 'sun' : 'moon';
  if (code === 2) return isDay ? 'part-day' : 'part-night';
  if (code === 3) return 'cloud';
  if (code === 45 || code === 48) return 'fog';
  if ((code >= 71 && code <= 77) || code === 85 || code === 86) return 'snow';
  if (code >= 95) return 'storm';
  if ((code >= 51 && code <= 67) || (code >= 80 && code <= 82)) return 'rain';
  return 'cloud';
}

/** Eskiz: güneşli/parçalıda sıcak renk (--warn), diğerlerinde --text-2. */
export function wxWarm(kind: WxKind): boolean {
  return kind === 'sun' || kind === 'part-day';
}

/** Yerel saat ("2026-12-16T14:00") gündüz mü: kaba kural 07:00–18:59 (saatlik veride gündüz bilgisi yok). */
export function hourIsDay(time: string): boolean {
  const h = Number(time.slice(11, 13));
  return h >= 7 && h < 19;
}

/** Saatlik şerit: şimdiki saatten sonraki `n` saat (ilk satır şimdiki saattir), "15:00" etiketiyle. */
export function nextHours(hourly: Hour[], n = 4): (Hour & { label: string })[] {
  const rest = hourly.length > n ? hourly.slice(1) : hourly;
  return rest.slice(0, n).map(h => ({ ...h, label: h.time.slice(11, 16) }));
}

/** Derece: yuvarlanır, "-0" yazılmaz. */
export function deg(t: number | null | undefined): string {
  if (t == null || !Number.isFinite(t)) return '–';
  const r = Math.round(t);
  return `${r === 0 ? 0 : r}°`;
}

const pad = (n: number) => String(n).padStart(2, '0');

/** Bildirim saati: bugün "14:21", dün "Dün", daha eski "12 Ara". */
export function notifTime(at: number, now: Date): string {
  const d = new Date(at);
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const diff = Math.round((day(now) - day(d)) / 86_400_000);
  if (diff <= 0) return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  if (diff === 1) return 'Dün';
  return d.toLocaleDateString('tr-TR', { day: 'numeric', month: 'short' });
}

/** Okunmamış: panelin son açılışından sonra gelenler (ilk açılışta hiçbiri). */
export function unreadIds(list: Notif[], lastSeen: number | null): Set<number> {
  if (lastSeen == null) return new Set();
  return new Set(list.filter(n => n.at > lastSeen).map(n => n.id));
}

/** Simge yokken baş harf (Türkçe büyük harf). */
export function initial(name: string): string {
  const c = name.trim().charAt(0);
  return c ? c.toLocaleUpperCase('tr-TR') : '?';
}

/** Bildirim satırındaki baş harf rozetinin rengi: uygulama adından sabit bir seçim. */
export function tint(name: string): number {
  let h = 0;
  for (const ch of name) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return h % 5;
}

/**
 * Kısıtlayıcı: ilk çağrı hemen, sonra en çok `ms`'de bir; aradaki son değer pencere sonunda gönderilir (kaydırıcı
 * bırakıldığında son değer kaybolmaz). `flush` bekleyeni hemen gönderir.
 */
export function throttle<A extends unknown[]>(fn: (...args: A) => void, ms: number): ((...args: A) => void) & { flush: () => void } {
  let last = -Infinity;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let pending: A | null = null;
  const fire = () => {
    timer = null;
    if (!pending) return;
    const args = pending;
    pending = null;
    last = Date.now();
    fn(...args);
  };
  const run = (...args: A) => {
    pending = args;
    const wait = ms - (Date.now() - last);
    if (wait <= 0 && !timer) fire();
    else if (!timer) timer = setTimeout(fire, Math.max(0, wait));
  };
  run.flush = () => {
    if (timer) clearTimeout(timer);
    fire();
  };
  return run;
}

/** Sağ tık menüsünün içeriği (src-tauri/src/dock/menu.rs `View`). Satır kimliği seçilince aynen geri gönderilir. */
export type MenuView = {
  key: string;
  name: string;
  note: string;
  icon: string | null;
  windows: { hwnd: number; title: string }[];
  sections: { title: string | null; rows: { id: string; icon: string; label: string; danger: boolean }[] }[];
};
