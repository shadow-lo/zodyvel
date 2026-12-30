// Yalnız tarayıcı önizlemesi (pnpm dev, /dock.html): örnek uygulamalar ve tepsi. Uygulama derlemesine girmez.
import { pixelToneById } from '../lib/pixel';
import type { AiRow } from './panel-view';
import { defaultSettings, type Settings } from '../lib/types';

/** Adresteki `tema`, `zemin` ve `piksel` ile örnek ayarlar (panel ve menü). */
export function demoSettings(q: URLSearchParams): Settings {
  const tone = q.get('piksel');
  return { ...defaultSettings, appearance: { ...defaultSettings.appearance, theme: q.get('tema') ?? 'gece', surface: q.get('zemin') ?? 'siyah', layout: tone ? 'pixel' : 'tabs', pixelTone: pixelToneById(tone ?? undefined).id } };
}

const svg = (body: string) => `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">${body}</svg>`)}`;

export const demoIcons: Record<string, string> = {
  'pin:dosya': svg('<path d="M3 8a3 3 0 0 1 3-3h6l3 3h11a3 3 0 0 1 3 3v3H3z" fill="#e79a1c"/><path d="M3 12h26v12a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3z" fill="#ffcc4d"/>'),
  'pin:tarayici': svg('<circle cx="16" cy="16" r="13" fill="#2f7df0"/><circle cx="16" cy="16" r="5.5" fill="#fff"/><circle cx="16" cy="16" r="4" fill="#1c5fca"/>'),
  'pin:kod': svg('<rect x="3" y="3" width="26" height="26" rx="7" fill="#1580c9"/><path d="M12.5 11l-5 5 5 5M19.5 11l5 5-5 5" fill="none" stroke="#fff" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>'),
  'pin:muzik': svg('<circle cx="16" cy="16" r="13" fill="#25b862"/><path d="M13 21V11l8-1.5V19" fill="none" stroke="#06290f" stroke-width="2.2"/>'),
};

export const demoItems = [
  { key: 'pin:dosya', pinId: 'dosya', name: 'Dosya Gezgini', windows: [1], active: false, flashing: false },
  { key: 'pin:tarayici', pinId: 'tarayici', name: 'Tarayıcı', windows: [2, 3], active: true, flashing: false },
  { key: 'pin:kod', pinId: 'kod', name: 'Kod düzenleyici', windows: [4], active: false, flashing: false },
  { key: 'pin:muzik', pinId: 'muzik', name: 'Müzik', windows: [], active: false, flashing: false },
  { key: 'not', pinId: null, name: 'Notlar', windows: [5], active: false, flashing: false },
  { key: 'uc', pinId: null, name: 'Terminal', windows: [6], active: false, flashing: false },
];

/** Zody panelinin adsız satırları: `?ai=bos` oturumsuz, `?ai=cok` altı oturum. */
export function demoAiRows(): AiRow[] {
  const now = Date.now();
  const mode = new URLSearchParams(location.search).get('ai');
  const all = (['waiting_approval', 'running', 'done', 'error', 'waiting_input', 'running'] as const).map((status, i) => ({ key: i + 1, no: i + 1, status, statusSince: now - (i * 4 + 2) * 60_000, lastSeen: now, holding: false, busy: true }));
  return mode === 'bos' ? [] : mode === 'cok' ? all : all.slice(0, 3);
}

export const demoTray = [{ id: 'x', label: 'Örnek', promoted: false, icon: null }];

const row = (id: string, icon: string, label: string, danger = false) => ({ id, icon, label, danger });
export const demoMenu = {
  key: 'tarayici',
  name: 'Tarayıcı',
  note: '2 pencere açık',
  icon: demoIcons['pin:tarayici']!,
  windows: [
    { hwnd: 2, title: 'Hava durumu: 10 günlük' },
    { hwnd: 3, title: 'Proje notları' },
  ],
  sections: [
    { title: null, rows: [row('new|a', 'plus', 'Yeni pencere'), row('unpin|a', 'unpin', "Dock'tan çıkar"), row('admin|a', 'shield', 'Yönetici olarak çalıştır'), row('reveal|a', 'folder', 'Dosya konumunu aç')] },
    { title: 'Görevler', rows: [row('jump|0', 'open', 'Yeni gizli pencere')] },
    { title: 'Son kullanılanlar', rows: [row('doc|0', 'file', 'rapor.pdf'), row('doc|1', 'file', 'plan.html')] },
    { title: null, rows: [row('close|a', 'close', 'Bütün pencereleri kapat', true)] },
    { title: null, rows: [row('end|a', 'end', 'Görevi sonlandır', true)] },
  ],
};

/** Gizli simgenin menüsü (`/flyout.html?panel=menu&tepsi`): "Uygulamayı kapat" tarayıcıda hep soruya düşer. */
export const demoTrayMenu = {
  key: 'tray:ornek',
  name: 'Sohbet',
  note: 'Bildirim alanı',
  icon: demoIcons['pin:tarayici']!,
  windows: [],
  sections: [
    { title: null, rows: [row('tray-open|a', 'window', 'Aç'), row('tray-reveal|a', 'folder', 'Dosya konumunu aç')] },
    { title: null, rows: [row('tray-own|a', 'list', 'Uygulamanın kendi menüsü'), row('tray-quit|a', 'close', 'Uygulamayı kapat', true)] },
  ],
};

/** Ses paneli (`/flyout.html?panel=volume`). */
export const demoVolume = {
  controls: { wifi: true, wifiName: 'Ev', bluetooth: true, volume: { level: 64, muted: false, device: 'Kulaklık (Bluetooth)' }, dark: false },
  outputs: [
    { id: 'a', name: 'Kulaklık', kind: 'Bluetooth', default: true },
    { id: 'b', name: 'Hoparlör', kind: 'Realtek Audio', default: false },
  ],
  battery: { percent: 82, plugged: false, charging: false, saver: false, minutesLeft: 252 },
  music: { title: 'Gece Yolculuğu', artist: 'Örnek Sanatçı', app: 'Müzik', playing: true, positionMs: 0, durationMs: 0, updatedAt: 0, artId: null, canToggle: true, canNext: true, canPrev: true, canSeek: false, demo: true },
  mixer: {
    system: { pid: 0, exe: null, name: 'Sistem sesleri', level: 40, muted: false, active: false, system: true },
    apps: [
      { pid: 1, exe: null, name: 'Tarayıcı', level: 80, muted: false, active: true, system: false },
      { pid: 2, exe: null, name: 'Müzik', level: 55, muted: false, active: true, system: false },
      { pid: 3, exe: null, name: 'Oyun', level: 30, muted: true, active: false, system: false },
    ],
  },
  icons: { 1: demoIcons['pin:tarayici']!, 2: demoIcons['pin:muzik']! } as Record<number, string>,
};
