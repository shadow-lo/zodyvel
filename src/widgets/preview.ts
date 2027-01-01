// Yalnız tarayıcı önizlemesi (pnpm dev, /widgets.html): örnek veri. Uygulama derlemesine girmez (data.svelte.ts).
// Adresle denenebilenler: ?boy=min|s|m|l|uzun (bütün kartlar o boyda), ?durum=bos|kapali|yukleniyor|hata|dolu,
// ?tema=gunbatimi&ada=lacivert (lib/theme.ts), ?duvar=acik|siyah, ?siyah ya da ?renkli (görünüm), ?gece, ?kapaksiz (müzik), ?yalniz=note,todos.
// Çentikteki ray (/widgets-drawer.html?ray=ai|system, DrawerRoot.svelte): ?derece (derece ortada), ?derecesiz (aranıyor, kart uyuyor),
// ?derecesiz=yok (hiç vermiyor), ?sicak, ?kartsiz (ekran kartı yok), ?logo, ?bekliyor, ?limitsiz, ?tek (bir halka), ?tekhesap,
// Göstergeler: ?halka=6 (kaç halka seçili), ?derece, ?derecesiz ve ?sicak burada da geçerli.
// ?kapali=ai,aisiz,system (modülü kapalı), ?hareket=less|off.
import { tick } from 'svelte';
import { demoAgents, demoMusic, demoToday } from '../lib/demo';
import { applyTheme } from '../lib/theme';
import type { PlanAccount } from '../lib/types';
import type { wd } from './data-core.svelte';
import { setLook } from './data-core.svelte';
import { SIZES, SPEC, type SizeName } from './layout';
import { WIDGET_IDS, type WidgetId } from './model';

const WALLS = {
  koyu: 'radial-gradient(75% 110% at 88% 100%, color-mix(in oklab, var(--accent-2) 32%, transparent), transparent 62%), radial-gradient(80% 120% at 6% 0, color-mix(in oklab, var(--accent) 44%, transparent), transparent 66%), #1d2030',
  acik: 'radial-gradient(75% 110% at 88% 100%, color-mix(in oklab, var(--accent-2) 30%, transparent), transparent 62%), radial-gradient(80% 120% at 6% 0, color-mix(in oklab, var(--accent) 26%, transparent), transparent 66%), #eef0f4',
  siyah: '#000',
};

/** Örnek kapak (çizim): gerçek kapak tarayıcıda gelmez. */
const COVER = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="g" x2="0" y2="1"><stop stop-color="#1b1f4b"/><stop offset=".45" stop-color="#5b3b7a"/><stop offset=".65" stop-color="#e8785f"/></linearGradient></defs><rect width="100" height="100" fill="url(#g)"/><circle cx="68" cy="30" r="11" fill="#ffe3b8"/><path d="M0 65L16 52l12 9 17-16 19 18 14-9 22 11v35H0z" fill="#17152e"/></svg>')}`;

export function fill(target: typeof wd, themed = true): void {
  const q = new URLSearchParams(location.search);
  setLook(q.has('renkli') ? 'color' : q.has('siyah') ? 'black' : 'island');
  target.cute = q.has('tatli');
  if (themed) applyTheme(q.get('tema') ?? 'gece', q.get('ada') ?? 'siyah', 'tabs');
  document.body.style.background = WALLS[(q.get('duvar') ?? 'koyu') as keyof typeof WALLS];
  const only = q.get('yalniz')?.split(',') as WidgetId[] | undefined;
  target.list = only ?? [...WIDGET_IDS];
  target.drawerList = only ?? ['clock', 'weather', 'music', 'water', 'timer', 'todos', 'calendar'];
  const boy = q.get('boy') as SizeName | 'min' | 'uzun' | null;
  if (boy) {
    const size = (id: WidgetId) => (boy === 'min' ? SPEC[id].min : boy === 'uzun' ? { w: 176, h: 368 } : SIZES[boy]);
    let x = 16;
    let y = 16;
    let tall = 0;
    target.places = target.list.map(id => {
      const { w, h } = size(id);
      if (x + w > innerWidth) [x, y, tall] = [16, y + tall + 16, 0];
      const place = { id, screen: 'önizleme1', x, y, w, h };
      x += w + 16;
      tall = Math.max(tall, h);
      return place;
    });
    target.drawerPlaces = target.drawerList.map((id, i) => ({ id, screen: 'drawer', x: 0, y: i * 400, ...size(id) }));
  }
  const now = Date.now();
  const account = (slot: 1 | 2, label: string, five: number, week: number): PlanAccount => ({ slot, label, dir: '', entry: 'cli', at: now, fiveHour: { pct: five, resetsAt: now + 8_000_000 }, sevenDay: { pct: week, resetsAt: now + 300_000_000 } });
  target.agents = demoAgents();
  target.limits = [account(1, 'İş', 62, 38), account(2, 'Kişisel', 91, 80)];
  target.music = demoMusic();
  target.today = demoToday();
  target.note = 'Sürüm fikri:\n• Dock ve ada aynı şekli konuşsun\n• Kartlar masaüstünden kullanılsın';
  target.artUrl = q.has('kapaksiz') ? null : COVER;
  Object.assign(target, { baseRead: true, aiRead: true, musicRead: true, waterRead: true });
  target.waterOn = true;
  target.waterGoal = 8;
  target.glasses = 4;
  target.waterWeek = [6, 8, 5, 3, 4, 8];
  target.weatherOn = true;
  target.weatherCity = 'İzmir';
  const hourly = [8.6, 9, 10, 11, 11.5, 12, 12, 11, 10, 10, 9, 8, 8, 7].map((temp, i) => ({ time: `2026-12-22T${String(9 + i).padStart(2, '0')}:00`, temp, code: [2, 2, 1, 0, 0, 0, 0, 1, 2, 3, 3, 61, 61, 61][i]! }));
  target.weather = { city: 'İzmir', temp: 9, feels: 7, code: 2, isDay: !q.has('gece'), wind: 14, min: 5, max: 12, rain: 20, at: now, stale: false, hourly, days: [{ min: 5, max: 12, code: 2, weekday: 6 }, { min: 6, max: 14, code: 0, weekday: 0 }, { min: 4, max: 11, code: 61, weekday: 1 }] };
  target.nobet = { on: true, looked: true, daysAgo: 0, ciRed: ['o/api'], ciRedCount: 1, reviews: 2, newForks: 1, pushedForks: 0, newIssues: 0, newPulls: 0, local: 1 };
  target.load = { cpu: 34, ramUsedGb: 9.1, ramTotalGb: 15.8, gpus: [{ name: 'NVIDIA GeForce RTX 4060 Laptop GPU', util: 41, vramUsedGb: 3.2, vramTotalGb: 8 }] };

  // Sistem grafiği dolu görünsün: son iki dakika, kart kurulduktan sonra art arda verilir.
  const last = target.load;
  setTimeout(async () => {
    for (let i = 59; i >= 0 && target.load; i--) {
      const wave = (a: number) => Math.round(a * Math.sin(i / 5) + (a / 2) * Math.sin(i / 1.7));
      target.load = { ...last, cpu: last.cpu + (i ? wave(14) : 0), ramUsedGb: last.ramUsedGb - i * 0.02, gpus: last.gpus!.map(g => ({ ...g, util: g.util + (i ? wave(20) : 0) })) };
      await tick();
    }
  }, 300);

  const only1 = (ids: string[]) => ids.map((id, i) => ({ id, on: !q.has('tek') || i === 0 }));
  target.rail = {
    ai: only1(['claude1', 'claude2', 'codex']), aiFace: q.has('logo') ? 'logo' : 'zody', system: only1(['cpu', 'gpu', 'ram']), systemFace: q.has('derece') ? 'temp' : 'icon',
    limits: !q.has('limitsiz'), names: q.has('tekhesap') ? ['', ''] : ['İş', 'Kişisel'], second: !q.has('tekhesap'),
  };
  if (q.has('tekhesap') || q.has('limitsiz')) target.limits = q.has('limitsiz') ? [] : target.limits.slice(0, 1);
  const count = Number(q.get('halka') ?? 4);
  target.gauges = { rings: ['cpu', 'gpu', 'ram', 'claude1', 'claude2', 'codex'].map((id, i) => ({ id, on: i < count })), face: q.has('derece') ? 'temp' : 'icon' };
  target.motion = (q.get('hareket') ?? 'full') as typeof wd.motion;
  target.waiting = q.has('bekliyor');
  target.agents = target.agents.map((a, i) => ({ ...a, account: i % 2 ? 2 : 1, status: q.has('bekliyor') && i === 1 ? 'waiting_approval' : a.status }));
  const never = q.get('derecesiz') === 'yok';
  Object.assign(target.load, { cpuName: 'AMD Ryzen 5 6600H with Radeon Graphics' }, q.has('derecesiz') ? { cpuNoTemp: never ? 'missing' : 'searching' } : { cpuTemp: 62 });
  target.load.gpus = q.has('kartsiz') ? [] : [{ name: 'NVIDIA GeForce RTX 3050 Ti Laptop GPU', util: q.has('sicak') ? 96 : 58, vramUsedGb: 1.8, vramTotalGb: 4, rail: true, ...(q.has('derecesiz') ? { noTemp: never ? ('missing' as const) : ('asleep' as const) } : { temp: q.has('sicak') ? 92 : 67, hot: q.has('sicak') }) }];

  const off = q.get('kapali')?.split(',') ?? [];
  target.noAi = off.includes('aisiz');
  target.agentsOn = !target.noAi && !off.includes('ai');
  target.systemOn = !off.includes('system');

  const durum = q.get('durum');
  if (durum === 'bos') {
    target.agents = [];
    target.limits = [];
    target.music = null;
    target.today = { ...target.today, events: [], todos: [], meters: [] };
    target.note = '';
    target.glasses = 0;
    target.waterWeek = [0, 0, 0, 0, 0, 0];
    target.nobet = { ...target.nobet, ciRedCount: 0, reviews: 0, newForks: 0, local: 0 };
  } else if (durum === 'kapali') {
    target.agentsOn = target.todayOn = target.todosOn = target.timerOn = target.musicOn = target.systemOn = target.waterOn = false;
    target.weatherCity = '';
    target.nobet = { ...target.nobet, on: false };
  } else if (durum === 'yukleniyor' || durum === 'hata') {
    target.today = target.nobet = target.weather = target.load = null;
    // Tarayıcıda Rust yok: ilk okuma hemen boş döner ve bayrakları değiştirir; istenen durum ondan sonra yazılır.
    const set = () => (target.todayMissed = target.nobetMissed = target.weatherMissed = durum === 'hata');
    set();
    setTimeout(set, 700);
  } else if (durum === 'dolu') {
    // Uzun yazılar ve taşan listeler.
    const long = 'Müşteriyle görüşme notlarını temize çek ve ekibe gönder';
    target.agents = demoAgents().map((a, i) => ({ ...a, project: i ? a.project : 'cok-uzun-bir-proje-adi-olan-depo', status: i === 1 ? ('waiting_approval' as const) : a.status }));
    target.music = { ...demoMusic(), title: 'Bitmeyen Senfoninin Uzun Adlı İkinci Bölümü', artist: 'Örnek Oda Orkestrası ve Korosu', playing: false };
    target.today.todos = Array.from({ length: 12 }, (_, i) => ({ id: 50 + i, text: i % 3 ? `İş ${i + 1}` : long, done: i > 8, tag: i % 4 ? '' : 'Zodyvels' }));
    target.today.meters[0]!.endsAt = now + 14 * 60_000;
    target.today.meters[0]!.name = 'Derin çalışma ve odak';
    target.note = `${long}. `.repeat(5).slice(0, 280);
    target.glasses = 11;
    target.load.cpu = 97;
    target.load.gpus = [{ name: 'Intel(R) UHD Graphics', util: 6, vramUsedGb: 0, vramTotalGb: 0 }, target.load.gpus![0]!];
    target.weather = { ...target.weather, temp: -12, code: 95, stale: true, hourly: [], city: 'Afyonkarahisar' };
    target.nobet = { ...target.nobet, ciRedCount: 3, ciRed: ['o/api', 'o/site', 'o/zodyvel-releases'], newForks: 2, pushedForks: 1, newIssues: 1, newPulls: 3, local: 4 };
  }
}
