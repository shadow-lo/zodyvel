// Taşma taramasının ekranları (tara.mjs). Her sahne sayfada çalışan kısa bir kod: ekranı o duruma getirir.
// Düğmeler yazıyla değil sınıfla bulunur (yazı dile göre değişir).
import { defaultFeatures, defaultSettings } from '../../../src/lib/types.ts';

const ISLAND = ['zody', 'clock', 'cockpit', 'tabs', 'pixel-silver', 'pixel-candy', 'pixel-winter'];
const LOOKS = ['sade', 'pixel-silver', 'pixel-candy', 'pixel-winter'];
const tone = theme => (theme.startsWith('pixel-') ? theme.slice(6) : null);

/** Her özelliği açık ayarlar: bütün sekmeler ve satırlar görünür. */
const settings = theme => {
  const s = structuredClone(defaultSettings);
  const f = defaultFeatures();
  for (const [k, v] of Object.entries(f)) if (typeof v === 'boolean' && !['miniMenu', 'resultHold'].includes(k)) f[k] = true;
  Object.assign(f, { widgetWeather: true, weatherCity: 'İzmir' });
  s.features = f;
  s.modules = { ...s.modules, brain: true, phone: true };
  s.island = { ...s.island, welcomed: true, greet: false, winterAsk: 'done', volumeOsd: true, lastSeenVersion: '0.13.3', motion: 'off' };
  s.appearance = { ...s.appearance, layout: tone(theme) ? 'pixel' : theme === 'sade' ? 'tabs' : theme, pixelTone: tone(theme) ?? 'silver' };
  s.apps = [
    { id: 'demo-code', name: 'Kod', target: 'C:\\Örnek\\Code.exe' },
    { id: 'demo-music', name: 'Müzik', target: 'C:\\Örnek\\Music.exe' },
    { id: 'demo-site', name: 'GitHub', target: 'https://github.com' },
  ];
  s.start = { ...s.start, enabled: true };
  s.winNotes = { on: true, apps: [] };
  return s;
};

const HELP = `
  globalThis.bekle = ms => new Promise(r => setTimeout(r, ms));
  globalThis.tikla = async (sel, i = 0) => { const l = [...document.querySelectorAll(sel)].filter(e => e.getClientRects().length); const e = l.at(i); if (!e) throw new Error('yok: ' + sel); e.click(); await bekle(250); };
`;
const tab = (id, level = 2) => `ada.notices.entries = []; adaData.approvals = []; ada.island = { level: ${level}, tab: '${id}' }; await bekle(300);`;
const closed = `ada.greeter.greeting = null; ada.notices.entries = []; adaData.approvals = []; ada.island = { level: 0, tab: 'ai' }; await bekle(400);`;
const ask = kind => `const d = await import('/src/lib/demo.ts'); adaData.approvals = [d.demoApproval(adaData.agents[0], '${kind}')];`;
const toast = o => `${closed} ada.notices.show(${JSON.stringify({ key: 'k', tab: 'ai', mood: 'idle', ...o })}, 60000);`;
const remote = o => `${closed} const r = await import('/src/lib/remote.svelte.ts'); Object.assign(r.remote, { state: ${JSON.stringify({ active: true, state: 'running', pauseReason: null, pauseDetail: null, step: 4, stepLimit: 40, remainingMs: 240000, limitMs: 600000, allowed: ['notepad.exe'], end: null, endDetail: null, ...o })}, at: Date.now() });`;
const noRemote = `const r = await import('/src/lib/remote.svelte.ts'); r.remote.state = null;`;

const island = {
  // Açık ekranlar
  'ai-mini': tab('ai', 1),
  'ai-onay': `${tab('ai', 1)} ${ask('permission')}`,
  'ai-soru': `${tab('ai', 1)} ${ask('question')}`,
  'ai-plan': `${tab('ai', 1)} ${ask('plan')}`,
  'ai-ayrinti': tab('ai'),
  'ai-ayrinti-onay': `${tab('ai')} ${ask('permission')}`,
  'ai-ayrinti-soru': `${tab('ai')} ${ask('question')}`,
  'ai-ayrinti-plan': `${tab('ai')} ${ask('plan')}`,
  'ai-sekme2': `${tab('ai')} await tikla('.content nav.tabs button', 1);`,
  'ai-sekme3': `${tab('ai')} await tikla('.content nav.tabs button', 2);`,
  'ai-oturum3': `${tab('ai')} adaData.selected = 'demo-c2'; await bekle(300);`,
  'ai-kullanim': `adaData.selected = null; ${tab('ai')} adaData.usageOpen = true; await bekle(300);`,
  yaz: `adaData.usageOpen = false; ada.island = { level: 1, tab: 'ai', write: true }; await bekle(400);`,
  ara: `ada.island = { level: 1, tab: 'ai', search: true }; await bekle(500);`,
  karsilama: `adaData.settings.appearance.tabsHome = 'welcome'; ${tab('ai', 1)}`,
  menu: `adaData.settings.appearance.tabsHome = 'ai'; adaData.settings.features.miniMenu = true; ${tab('ai', 1)}`,
  github: `adaData.settings.features.miniMenu = false; ${tab('ai')} (await import('/src/lib/sources.svelte.ts')).hub.detail = 'github'; await bekle(900);`,
  'github-2': `await tikla('.content [role=tab]', 1);`,
  'github-3': `await tikla('.content [role=tab]', 2);`,
  saat: `(await import('/src/lib/sources.svelte.ts')).hub.detail = null; ${tab('clock')}`,
  kokpit: tab('cockpit'),
  'kokpit-mini': tab('cockpit', 1),
  gelenler: tab('inbox'),
  baglam: tab('context'),
  muzik: tab('music'),
  bugun: tab('today'),
  yapilacak: tab('todos'),
  ajanda: tab('agenda'),
  'ajanda-ay': `${tab('agenda')} await tikla('.content .seg button, .content [role=radio], .content [role=tab]', 1);`,
  modlar: tab('modes'),
  'modlar-acik': `${tab('modes')} const t = await import('/src/lib/today.ts'); const m = adaData.today; m.mode = t.startMode(m.modes[0], 45, Date.now(), true); await bekle(300);`,
  mail: `adaData.today.mode = null; ${tab('mail')}`,
  pc: tab('pc'),
  raf: tab('shelf'),
  zody: tab('zody'),
  'zody-sohbet': `${tab('zody')} const c = await import('/src/lib/chat.svelte.ts'); await c.ask?.('yardım'); await bekle(500);`,
  metre: tab('meters'),
  'metre-yeni': `${tab('meters')} await tikla('.content button.new, .content button.add, .content .ghost', -1);`,
  uygulama: tab('apps'),
  // Kapalı ada
  hap: closed,
  'hap-ara-ai': `${closed} ada.notch.peekKey = ada.notch.view.lead?.key ?? null; await bekle(500);`,
  'hap-ara-2': `${closed} ada.notch.peekKey = ada.notch.view.bubbles[0]?.key ?? null; await bekle(500);`,
  'hap-ara-3': `${closed} adaData.settings.notch = { ...adaData.settings.notch, miniAi: false, miniMusic: false, miniTimer: false }; ada.notch.peekKey = ada.notch.view.lead?.key ?? null; await bekle(500);`,
  'hap-ara-4': `ada.notch.peekKey = ada.notch.view.bubbles[0]?.key ?? null; await bekle(500);`,
  ses: `ada.notch.peekKey = null; ${closed} ada.notch.volumeOsd({ level: 64, muted: true }); `,
  sarj: `ada.notch.osd = null; ${closed} ada.notch.charge = { kind: 'plug', percent: 64, minutes: 80, at: Date.now() };`,
  'sarj-dolu': `ada.notch.charge = { kind: 'full', percent: 100, minutes: null, at: Date.now() };`,
  'kart-onay': `ada.notch.charge = null; ${closed} ${ask('permission')}`,
  'kart-soru': `${closed} ${ask('question')}`,
  'kart-plan': `${closed} ${ask('plan')}`,
  'kart-bitti': `${closed} adaData.agents[0].status = 'done'; await bekle(600);`,
  'kart-hata': `${closed} adaData.agents[0].status = 'running'; await bekle(200); adaData.agents[0].status = 'error'; await bekle(600);`,
  'kart-not': toast({ title: 'Fork eklemek için onayın lazım', detail: 'Kart Zody sohbetinde seni bekliyor', mood: 'attention' }),
  'kart-pil': `${closed} ada.notices.batteryChanged({ percent: 30, plugged: false, charging: false, saver: false, minutesLeft: 40 }, { percent: 10, plugged: false, charging: false, saver: false, minutesLeft: 12 });`,
  'kart-su': `${closed} const w = await import('/src/lib/water.ts'); ada.notices.show(w.waterToast(new Date(2026, 1, 1, 15), 3, 8, 9, 21), 60000);`,
  'kart-su-icti': `await tikla('.stage button, .content button', 0);`,
  'kart-sayac': `${closed} (await import('/src/lib/store.svelte.ts')).timerFinished(25);`,
  'kart-mod': `${closed} (await import('/src/lib/store.svelte.ts')).modeFinished({ id: 'work', name: 'Çalışma', color: '#5b9cff', icon: 'brief', minutes: 45, reopen: ['Discord'], closed: ['Discord'] });`,
  'kart-plan-saati': `${closed} (await import('/src/lib/store.svelte.ts')).eventReached({ id: 1, title: 'Diş hekimi', time: '15:00', lead: 30, minutes: 60, color: '#4fcf86' });`,
  'kart-engellenen': `${closed} ada.notices.openDenied('demo-c1');`,
  'kart-win': `${closed} ada.notices.winNote({ id: 1, app: 'WhatsApp', aumid: 'x', title: 'Ayşe', body: 'Akşam geliyor musun?' });`,
  'uzak-calisiyor': remote({}),
  'uzak-girdi': remote({ state: 'paused', pauseReason: 'input' }),
  'uzak-uygulama': remote({ state: 'paused', pauseReason: 'app', pauseDetail: 'chrome.exe' }),
  'uzak-kart': remote({ state: 'paused', pauseReason: 'card', pauseDetail: 'Dosyayı kaydet' }),
  selam: `${noRemote} adaData.held = []; adaData.agents = []; adaData.music = null; adaData.today = { ...adaData.today, meters: [], mode: null }; await bekle(400); ${closed} ada.greeter.info = '15:00 · Diş hekimi'; ada.greeter.greeting = 'hello';`,
  uyanis: `await bekle(100); ${closed} ada.greeter.wakeAsk = true; ada.greeter.greeting = 'wake';`,
  oobe: `${closed} ada.greeter.greeting = 'oobe';`,
  'tur-liste': `${closed} ada.greeter.tourKind = 'list'; ada.greeter.greeting = 'tour'; await bekle(500);`,
  'tur-klasik': `ada.greeter.greeting = null; await bekle(200); ada.greeter.tourKind = 'classic'; ada.greeter.greeting = 'tour'; await bekle(400);`,
  'kis-daveti': `${closed} await ada.winter.preview(); await bekle(500);`,
};

const panels = ['calendar', 'volume', 'power', 'tiles', 'menu', 'tray'];
const pages = ['ekran', 'ada', 'sekmeler', 'centik', 'widget', 'dock', 'baslat', 'cember', 'gorunum', 'ai', 'limit', 'zody', 'isler', 'mesaj', 'mail', 'github', 'gunluk', 'pc', 'bildirim', 'kisayol', 'sistem'];
const color = theme => (tone(theme) ? `&piksel=${tone(theme)}` : '');

/** Ayarlar'da sayfaya gider; `all`: "Diğer ayarlar" ve "?" açıklamaları da açık. */
const git = all => `${HELP} globalThis.git = async p => { const s = await import('/src/settings/state.svelte.ts'); s.ui.more[p] = ${all}; s.go(p); await bekle(400); if (${all}) document.querySelectorAll('.row .q[aria-expanded=false]').forEach(b => b.click()); await bekle(200); };`;
const ayarSayfa = {
  ...Object.fromEntries(pages.map(p => [p, `await git('${p}');`])),
  ...Object.fromEntries(['ai', 'system', 'widgets'].map(k => [`centik-${k}`, `const d = (await import('/src/lib/store.svelte.ts')).data; Object.assign(d.settings.features, { widgetsDesktop: false, widgetsDrawer: true, widgetsEdge: true, drawerKind: '${k}' }); await git('centik');`])),
  // Bugün'ün parçaları hem adada hem widget'ta kapalı: satırda "Yalnız widget'ta kullan" çıkar.
  ...Object.fromEntries(['gunluk', 'sekmeler'].map(k => [`${k}-kapali`, `const m = (await import('/src/lib/store.svelte.ts')).data.settings.modules; Object.assign(m, { todos: false, todosWidget: false, meters: false, metersWidget: true, pins: false }); await git('${k}');`])),
  // AI aracı ile cevaplama kapalı: izinler yine görünür, yalnız azaltılır.
  'zody-kapali': `const d = (await import('/src/lib/store.svelte.ts')).data.settings; d.modules.brain = false; d.brain = { ...d.brain, appOpenNoConfirm: true, allowedFolders: ['D:/Belgeler'] }; await git('zody');`,
  'widget-centikte': `await git('widget');`,
  'ekran-centikte': `await git('ekran');`,
  arama: `const i = document.querySelector('input[type=text]'); i.focus(); i.value = 'zody'; i.dispatchEvent(new Event('input', { bubbles: true })); await bekle(400);`,
};
const dockPrefs = { enabled: true, keepWindowsBar: false, autoHide: 'off', screens: 'primary', style: 'pill', size: 'large', widgets: ['weather', 'music'], looks: {}, zodyHere: false, searchButton: true, theme: 'same', panel: 'filled', endTask: false };
const ayar = t => ({ get_settings: settings(t), autostart_get: { enabled: true, error: null }, dock_get: { prefs: dockPrefs, taskbarHidden: true, error: null }, power_present: true, access_get: { level: 'mid', effective: 'mid', stopped: false }, audit_recent: [{ t: 1, zaman: '14:03:22', istek: '', seviye: 'low', eylem: 'music.control', ozet: '', onay: 'gerekmedi', onayMs: 0, sonuc: 'ok' }] });

export const SAHNELER = [
  { id: 'ada', page: 'index.html', w: 900, h: 520, themes: ISLAND, ready: 'window.ada', reply: t => ({ get_settings: settings(t) }), setup: () => `${HELP} await bekle(900);`, settle: 350, scenes: island },
  ...['', '&ince', '&cubuk', '&uc-ada', '&duzenle'].map(q => ({ id: `dock${q.replace('&', '-')}`, page: 'dock.html', w: 1920, h: 160, themes: LOOKS, query: t => q + color(t), setup: () => HELP })),
  { id: 'dock-bicim', page: 'dock.html', w: 1920, h: 160, themes: LOOKS, setup: () => HELP, query: t => `&aramasiz&bicim=ai:limit,music:dugme,weather:saat,water:bardak,system:cubuk,todos:sira,timer:halka,github:sayi${color(t)}` },
  ...panels.map(p => ({ id: `panel-${p}`, page: 'flyout.html', ready: "document.querySelector('.panel .body')?.children.length", w: p === 'tiles' ? 760 : 420, h: 760, themes: LOOKS, query: t => `&panel=${p}${color(t)}`, settle: 900 })),
  { id: 'panel-tepsi', page: 'flyout.html', ready: "document.querySelector('.panel .body')?.textContent.trim()", w: 420, h: 760, themes: LOOKS, query: t => `&panel=menu&tepsi${color(t)}`, settle: 900 },
  ...['island', 'band'].map(look => ({
    id: `baslat-${look}`, page: 'start.html', ready: "document.querySelector('.tabs .tab')", w: look === 'band' ? 1920 : 900, h: look === 'band' ? 700 : 820, themes: LOOKS, query: t => `&look=${look}${color(t)}`, settle: 900, setup: () => HELP,
    scenes: {
      ana: '',
      uygulamalar: `await tikla('.tabs .tab', 1);`,
      dosyalar: `await tikla('.tabs .tab', 2);`,
      projeler: `await tikla('.tabs .tab', 3);`,
      arama: `await tikla('.tabs .tab', 0); const i = document.querySelector('input'); i.focus(); i.value = 'not'; i.dispatchEvent(new Event('input', { bubbles: true })); await bekle(400);`,
    },
  })),
  { id: 'baslat-bos', page: 'start.html', ready: "document.querySelector('.tabs .tab')", w: 900, h: 820, themes: LOOKS, query: t => `&look=island&bos${color(t)}`, settle: 900 },
  ...['', 'min', 's', 'm', 'l', 'uzun'].map(b => ({ id: `widget${b && `-${b}`}`, page: 'widgets.html', ready: "document.querySelector('.widget')", w: 1920, h: 1400, themes: ['gece'], query: () => (b ? `&boy=${b}` : ''), settle: 1200 })),
  ...['bos', 'kapali', 'hata', 'dolu'].map(d => ({ id: `widget-${d}`, page: 'widgets.html', ready: "document.querySelector('.widget')", w: 1920, h: 1400, themes: ['gece'], query: () => `&durum=${d}`, settle: 1200 })),
  { id: 'widget-duzenle', page: 'widgets.html', ready: "document.querySelector('.widget')", w: 1920, h: 1400, themes: ['gece'], query: () => '&duzenle', settle: 1200 },
  { id: 'cekmece', page: 'widgets-drawer.html', ready: "document.querySelector('.widget')", w: 480, h: 900, themes: ['gece'], settle: 1000 },
  { id: 'cekmece-duzenle', page: 'widgets-drawer.html', ready: "document.querySelector('.widget')", w: 480, h: 900, themes: ['gece'], query: () => '&duzenle', settle: 1000 },
  // Ayarlar: uzun pencerede kapalı gelen her şey açık; "pencere" kullanıcının gördüğü boy.
  ...[['', 1000, 680], ['-dar', 760, 520]].flatMap(([id, w, h]) => [
    { id: `ayarlar${id}`, page: 'settings.html', w, h: 5000, themes: ['tabs', 'pixel-silver'], reply: ayar, setup: () => git(true), settle: 500, scenes: ayarSayfa },
    { id: `ayarlar${id}-pencere`, page: 'settings.html', w, h, themes: ['tabs', 'pixel-silver'], reply: ayar, setup: () => git(false), settle: 500, scenes: ayarSayfa },
  ]),
  { id: 'guncelleme', page: 'update.html', w: 460, h: 560, themes: ['tek'], reply: () => ({ update_state: { version: '0.13.4', current: '0.13.3', notes: 'Yenilikler\n- Dil desteği', phase: 'offer' } }) },
  { id: 'soru', page: 'ask.html', w: 760, h: 560, themes: ['tabs', 'pixel-silver'], reply: t => ({ get_settings: settings(t) }), ready: "document.querySelector('#app')" },
];
