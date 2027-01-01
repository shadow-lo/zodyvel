// Yalnız `pnpm dev`: menüyü tarayıcıda göstermek için örnek açılış ve veri. start.html?look=band&dock=1
// ?piksel=candy: Piksel temasının bir rengi (silver, candy, winter). ?karo: alan boşaltılmış. ?bos: sabit ve oturum yok; ?kapali: müzik, AI ve takvim modülleri kapalı.
import { demoAgents, demoLocalRepos, demoMusic, demoToday } from '../lib/demo';
import { defaultSettings, type PixelToneId, type Settings, type StartTile, type StartWidgets } from '../lib/types';
import type { sd } from './data.svelte';
import type { StartView } from './view';

const q = new URLSearchParams(typeof location === 'undefined' ? '' : location.search);
const NAMES = 'Google Chrome,Visual Studio Code,Dosya Gezgini,Spotify,WhatsApp,Outlook,Takvim,Terminal,Paint,Not Defteri,Steam,Ayarlar,Fotoğraflar,Film ve TV'.split(',');
const MORE = 'Audacity,Blender 5.2,Büyüteç,Çizim,Discord,Ekran Alıntısı Aracı,Git Bash,Görev Yöneticisi,Hesap Makinesi,Hızlı Yardım,Işık Odası,İndirme Yöneticisi,Kamera,Microsoft Edge,Notion,OBS Studio,Ölçek,Saat,Şifre Kasası,Unity,Üretici Araçları,XBOX,Yapışkan Notlar,7-Zip'.split(',');
const pin = (name: string) => ({ id: name, name });
const off = q.has('kapali');
const cleared: StartWidgets = { island: [], left: [], right: [], hidden: false };

/** ?w=limit:L,usage:M: alan bu karolarla açılır (Bantta solda). ?bekle: verileri daha gelmemiş. */
const tiles = (q.get('w') ?? '').split(',').filter(Boolean).map(x => ({ id: x.split(':')[0], size: x.split(':')[1] })) as StartTile[];

export const settings: Settings = {
  ...defaultSettings,
  ...(q.has('piksel') ? { appearance: { ...defaultSettings.appearance, layout: 'pixel', pixelTone: q.get('piksel') as PixelToneId } } : {}),
  modules: { ...defaultSettings.modules, ...(off ? { music: false, noAi: true, agenda: false, today: false } : { system: true }) },
  clock: { ...defaultSettings.clock, note: 'Ödeme sayfasında geri tuşu sepeti boşaltıyor. Yarın bak.' },
  features: { ...defaultSettings.features, planLimit: !q.has('limitsiz'), usage: true, sources: true, sourceGithub: true, localGit: true, widgetWeather: true, weatherCity: 'İzmir' },
  start: { enabled: true, look: 'island', ...(q.has('karo') ? { widgets: cleared } : tiles.length ? { widgets: { ...cleared, island: tiles, left: tiles } } : {}), pins: q.has('bos') ? [] : NAMES.map(pin), projects: q.has('bos') ? [] : [{ project: 'zodyvel', apps: ['Visual Studio Code', 'Terminal', 'Google Chrome'].map(pin) }, { project: 'tanıtım sitesi', apps: ['Visual Studio Code', 'Paint'].map(pin) }] },
};

export function fill(target: typeof sd): void {
  target.apps = [...NAMES, ...MORE].map(name => ({ ...pin(name), note: name === 'Unity' ? '6000.3.12f1' : '', admin: name !== 'Steam', place: name !== 'WhatsApp' }));
  const FILES: [string, string, number][] = [['Sürüm notları.docx', 'Belgeler', 10], ['mood.ts', 'zodyvel', 14], ['kapak-2.png', 'Resimler', 70], ['Aralık bütçesi.xlsx', 'Belgeler', 1500], ['fatura-aralik.pdf', 'İndirilenler', 1600], ['ekran-kaydi.mp4', 'Videolar', 4300], ['toplantı özeti.md', 'Belgeler', 7000], ['logo.svg', 'Masaüstü', 20000]];
  target.files = q.has('bos') ? [] : FILES.map(([name, place, minutes]) => ({ id: name, name, place, at: Date.now() - minutes * 60_000 }));
  target.agents = q.has('bos') ? [] : demoAgents();
  target.music = q.has('bos') ? null : demoMusic();
  target.today = demoToday();
  if (!q.has('bekle')) {
    const now = Date.now();
    const account = (slot: 1 | 2, label: string, five: number, week: number) => ({ slot, label, dir: '', entry: 'cli', at: now, fiveHour: { pct: five, resetsAt: now + 4_800_000 }, sevenDay: { pct: week, resetsAt: now + 300_000_000 } });
    target.limits = q.has('bos') ? [] : q.has('iki') ? [account(1, 'İş', 62, 29), account(2, 'Kişisel', 91, 80)] : [account(1, '', 62, 29)];
    target.work = q.has('bos') ? { activeMs: 0, files: 0, added: 0, removed: 0, days: [0, 0, 0, 0, 0, 0, 0] } : { activeMs: 11_520_000, files: 9, added: 412, removed: 96, days: [2.1, 3.4, 1.2, 4.6, 3.9, 2.8, 3.2].map(h => h * 3_600_000) };
    target.changes = { git: true, repos: q.has('bos') ? [] : demoLocalRepos().repos.map(r => ({ name: r.name, changes: r.files.length + r.more, ahead: r.ahead, failed: !!r.error })) };
    target.load = { cpu: 18, ramUsedGb: 9.7, ramTotalGb: 15.8, gpus: [{ name: 'NVIDIA GeForce RTX 4060 Laptop GPU', util: 7, vramUsedGb: 3.2, vramTotalGb: 8 }, ...(q.has('iki') ? [{ name: 'Intel(R) UHD Graphics', util: 4, vramUsedGb: 0, vramTotalGb: 0 }] : [])] };
  }
  if (q.has('bos')) target.today.meters = [];
  target.weather = { city: 'İzmir', temp: 9, feels: 7, code: 1, isDay: true, wind: 8, min: 5, max: 12, rain: 0, days: [], hourly: Array.from({ length: 13 }, (_, i) => ({ time: `2026-12-24T${String((new Date().getHours() + i) % 24).padStart(2, '0')}:00`, temp: 9 - i / 3, code: 1 })), at: Date.now() } as unknown as typeof target.weather;
}

export function view(search: string): StartView {
  const p = new URLSearchParams(search);
  const look = p.get('look') === 'band' ? 'band' : 'island';
  const dock = p.has('dock');
  const floating = look === 'island' && dock;
  return { look, floating, head: 20, side: look === 'island' ? 16 : 0, foot: floating ? 12 : 0, dock: look === 'band' && dock ? 94 : 0, dockOn: dock, hibernate: !p.has('beklet-yok'), glass: false, shot: false };
}
