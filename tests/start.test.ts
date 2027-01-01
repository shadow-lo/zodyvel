import { describe, expect, it } from 'vitest';
import { THEME_DEFS } from '../src/lib/theme';
import { defaultSettings } from '../src/lib/types';
import { PAGES } from '../src/settings/pages';
import { CONFIRM_AFTER, dayLine, feedsOf, fileHint, NO_FEEDS, fileIcon, letterOf, moveId, nearest, neighbour, pickRows, POWER, powerItems, pressPower, progress, projectList, searchRows, SETTING_PAGES, sortApps, togglePin, whenText, withLetters, zodyLine } from '../src/start/model';
import { readShot, startTabs, stepTab, week } from '../src/start/view';
import type { AgentSession, TodayData } from '../src/lib/types';

const modules = (patch: object) => ({ modules: { ...defaultSettings.modules, ...patch }, features: defaultSettings.features });
const app = (name: string, note = '') => ({ id: name, name, note, admin: true, place: true });

describe('Başlat menüsü sekmeleri', () => {
  it('AI oturumları kapalıysa ya da "AI kullanmıyorum" açıksa Projeler yok', () => {
    expect(startTabs(modules({})).map(t => t.id)).toEqual(['home', 'apps', 'files', 'projects']);
    expect(startTabs(modules({ agents: false })).map(t => t.id)).toEqual(['home', 'apps', 'files']);
    expect(startTabs(modules({ noAi: true })).map(t => t.id)).toEqual(['home', 'apps', 'files']);
    // Ayarlar daha okunmadı: kapalı olabilecek modülün sekmesi bir an görünüp kaybolmasın.
    expect(startTabs(undefined)).toHaveLength(3);
  });

  it('ok tuşları uçta sarar, tekerlek durur', () => {
    const tabs = startTabs(modules({}));
    expect(stepTab(tabs, 'home', 1, true)).toBe('apps');
    expect(stepTab(tabs, 'home', -1, true)).toBe('projects');
    expect(stepTab(tabs, 'projects', 1, true)).toBe('home');
    expect(stepTab(tabs, 'home', -1, false)).toBe('home');
    expect(stepTab(tabs, 'projects', 1, false)).toBe('projects');
    // Seçili sekme listeden kalktı (modül kapandı).
    expect(stepTab(startTabs(modules({ noAi: true })), 'projects', 1, true)).toBe('home');
  });
});

describe('Başlat menüsünün verisi', () => {
  it('kapalı modülün verisi istenmez', () => {
    expect(feedsOf(undefined)).toEqual(NO_FEEDS);
    expect(feedsOf(modules({ agents: false, music: false, agenda: false, today: false, system: false }))).toEqual(NO_FEEDS);
    expect(feedsOf(modules({ noAi: true })).ai).toBe(false);
    expect(feedsOf(modules({}))).toMatchObject({ ai: true, plans: true, todos: true, music: true });
    const weather = (widgetWeather: boolean, weatherCity: string) => feedsOf({ ...modules({}), features: { ...defaultSettings.features, widgetWeather, weatherCity } }).weather;
    expect([weather(true, 'İzmir'), weather(true, ''), weather(false, 'İzmir')]).toEqual([true, false, false]);
    const on = (m: object, f: object) => feedsOf({ modules: { ...defaultSettings.modules, ...m }, features: { ...defaultSettings.features, ...f } });
    expect([on({}, { planLimit: true }).limits, on({ noAi: true }, { planLimit: true }).limits]).toEqual([true, false]);
    expect([on({}, { usage: true }).usage, on({ agents: false }, { usage: true }).usage, on({}, { usage: false }).usage]).toEqual([true, false, false]);
    expect([on({}, { sources: true, sourceGithub: true, localGit: true }).git, on({}, { sources: false, sourceGithub: true, localGit: true }).git]).toEqual([true, false]);
  });

  it('Ayarlar sayfaları aynı', () => {
    expect(SETTING_PAGES).toEqual(PAGES.map(({ id, name }) => ({ id, name })));
  });

  it('takvim satırı: plan, yoksa açık iş; kapalı modülünki yazılmaz', () => {
    const now = new Date(2026, 11, 24, 9, 0);
    const today = {
      events: [{ id: 1, title: 'Toplantı', date: '2026-12-24', time: '10:30', minutes: 30 }],
      todos: [{ id: 1, text: 'Bitti', done: true }, { id: 2, text: 'Süt al', done: false }],
    } as unknown as TodayData;
    expect(dayLine(today, { plans: true, todos: true }, now)).toEqual({ title: 'Toplantı', sub: '1 sa 30 dk sonra', go: 'agenda' });
    expect(dayLine(today, { plans: false, todos: true }, now)).toEqual({ title: 'Süt al', sub: 'Tek iş kaldı', go: 'todos' });
    expect(dayLine(today, { plans: false, todos: false }, now)).toBeNull();
    expect(dayLine(null, { plans: true, todos: true }, now)).toBeNull();
  });

  it('Zody önce bekleyeni söyler', () => {
    const now = Date.now();
    const s = (project: string, status: AgentSession['status']) => ({ id: project, project, status, statusSince: now, lastSeen: now, step: 'Kod yazıyor', steps: [] }) as unknown as AgentSession;
    const line = zodyLine([s('blog', 'done'), s('api', 'waiting_approval'), s('site', 'running'), s('oyun', 'running')], now);
    expect(line).toMatchObject({ title: '1 oturum bekliyor', sub: 'api onay istiyor', waiting: true });
    expect(line.rows.map(r => r.project)).toEqual(['site', 'oyun']);
    expect(zodyLine([s('site', 'running')], now)).toMatchObject({ title: '1 oturum çalışıyor', sub: 'site: Kod yazıyor', waiting: false });
    expect(zodyLine([], now)).toMatchObject({ title: 'Açık oturum yok', rows: [] });
  });

  it('parçanın konumu çalarken ilerler, sonu geçmez', () => {
    const m = { positionMs: 60_000, durationMs: 200_000, updatedAt: 1000, playing: true };
    expect(progress(m, 41_000)).toEqual({ part: 0.5, at: '1:40', total: '3:20' });
    expect(progress({ ...m, playing: false }, 41_000)?.at).toBe('1:00');
    expect(progress(m, 9_000_000)?.part).toBe(1);
    expect(progress({ ...m, durationMs: 0 }, 0)).toBeNull();
  });
});

describe('Uygulama listesi', () => {
  it('Türkçe alfabe sırası, sayılar değerine göre', () => {
    const names = ['Zoom', 'İndirme', 'Çizim', 'Işık', 'Cetvel', 'Şifre', 'Saat', 'Ölçek', 'Oyun', 'Üretici', 'Unity 10', 'Unity 9'];
    expect(sortApps(names.map(n => app(n))).map(a => a.name)).toEqual(['Cetvel', 'Çizim', 'Işık', 'İndirme', 'Oyun', 'Ölçek', 'Saat', 'Şifre', 'Unity 9', 'Unity 10', 'Üretici', 'Zoom']);
    expect(sortApps([app('Unity', '6000.7'), app('Unity', '6000.3')]).map(a => a.note)).toEqual(['6000.3', '6000.7']);
  });

  it('harf yalnız grubunun ilkinde', () => {
    expect(withLetters(['ışık', 'Iğdır', 'indirme', '7-Zip'].map(n => app(n))).map(r => r.letter)).toEqual(['#', 'I', '', 'İ']);
    expect([letterOf('çizim'), letterOf('  x'), letterOf('')]).toEqual(['Ç', 'X', '#']);
  });
});

describe('Sabitler', () => {
  it('en çok 14; yer yoksa eklenmez, kaldırmak hep olur', () => {
    const full = Array.from({ length: 14 }, (_, i) => `a${i}`);
    expect(togglePin(full, 'yeni')).toBeNull();
    expect(togglePin(full, 'a3')).toHaveLength(13);
    expect(togglePin(['a'], 'b')).toEqual(['a', 'b']);
  });

  it('sürükleyince taşınır', () => {
    expect(moveId(['a', 'b', 'c'], 'a', 2)).toEqual(['b', 'c', 'a']);
    expect(moveId(['a', 'b', 'c'], 'c', 0)).toEqual(['c', 'a', 'b']);
    expect(moveId(['a', 'b'], 'x', 0)).toEqual(['a', 'b']);
  });

  it('en yakın yer ve ok tuşları', () => {
    const grid = [0, 1, 2, 3, 4].map(i => ({ x: (i % 3) * 100, y: Math.floor(i / 3) * 90 }));
    expect(nearest(grid, { x: 110, y: 70 })).toBe(4);
    expect(neighbour(grid, 0, 'ArrowRight')).toBe(1);
    expect(neighbour(grid, 1, 'ArrowDown')).toBe(4);
    expect(neighbour(grid, 4, 'ArrowUp')).toBe(1);
    expect(neighbour(grid, 1, 'ArrowUp')).toBe(-1);
    expect(neighbour(grid, 2, 'ArrowRight')).toBe(-1);
  });
});

describe('Başlat menüsünde arama', () => {
  const apps = ['Google Chrome', 'Çizim', 'Discord', 'Dosya Gezgini', 'Not Defteri'].map(n => app(n));
  const kinds = (q: string, o = { max: 8, ai: true }) => searchRows(q, apps, o).map(r => `${r.kind}:${r.title}`);

  it('uygulama önce, tarayıcı ve Zody hep sonda', () => {
    expect(kinds('d').slice(0, 2)).toEqual(['app:Discord', 'app:Dosya Gezgini']);
    expect(kinds('cizim')).toEqual(['app:Çizim', 'web:cizim', 'zody:cizim']);
    expect(kinds('  ')).toEqual([]);
    expect(kinds('d', { max: 5, ai: true })).toHaveLength(5);
  });

  it('AI kapalıysa Zody satırı ve Zody ayarları yok', () => {
    expect(kinds('zody', { max: 8, ai: false })).toEqual(['setting:Zodyvel', 'web:zody']);
  });

  it('Windows ayarı uygulamadan sonra, tarayıcıdan önce', () => {
    const windows = [{ id: 'w', name: 'Güç planı seçin', hint: 'Güç Seçenekleri', words: '' }];
    const rows = searchRows('güç', [app('Güçlü Uygulama')], { max: 8, ai: false, windows });
    expect(rows.map(r => `${r.kind}:${r.title}`)).toEqual(['app:Güçlü Uygulama', 'winset:Güç planı seçin', 'web:güç']);
    expect(rows[1]).toMatchObject({ id: 'w', hint: 'Güç Seçenekleri' });
  });

  it('hesap ve adres en üstte', () => {
    expect(searchRows('12*7+5', apps, { max: 8, ai: false })[0]).toMatchObject({ kind: 'calc', id: '89' });
    expect(kinds('github.com')[0]).toBe('url:github.com');
    expect(kinds('görünüm')[0]).toBe('setting:Görünüm');
  });
});

describe('Dosyalar', () => {
  const now = new Date(2026, 11, 24, 16, 30).getTime();
  const at = (day: number, hour: number, minute = 0) => new Date(2026, 11, day, hour, minute).getTime();

  it('zaman kısa ve Türkçe', () => {
    expect([now - 5000, at(24, 16, 20), at(24, 9), at(23, 23, 50), at(21, 12), at(3, 12)].map(t => whenText(t, now))).toEqual(['şimdi', '10 dk önce', '7 sa önce', 'dün', 'pazartesi', '3 Ara']);
    expect(whenText(new Date(2025, 4, 2).getTime(), now)).toBe('2 May 2025');
    // Saati ileride kalmış dosya.
    expect(whenText(now + 600_000, now)).toBe('şimdi');
    expect(fileHint({ id: '1', name: 'a', place: 'Belgeler', at: at(23, 9) }, now)).toBe('Belgeler, dün');
  });

  it('simge uzantıdan', () => {
    expect(['a.PNG', 'b.mp4', 'c.docx', 'png'].map(fileIcon)).toEqual(['image', 'image', 'doc', 'doc']);
  });

  it('aramada uygulamadan sonra gelir', () => {
    const files = [{ id: '1', name: 'Çizim notları.docx', place: 'Belgeler', at: now }];
    const rows = searchRows('çizim', [app('Çizim')], { max: 8, ai: false, files, now });
    expect(rows.map(r => r.kind)).toEqual(['app', 'file', 'web']);
    expect(rows[1]).toMatchObject({ id: '1', hint: 'Belgeler, şimdi' });
  });
});

describe('Projeler', () => {
  const now = Date.now();
  const s = (id: string, category: string, status: AgentSession['status']) => ({ id, project: `sohbet ${id}`, category, status, statusSince: now, lastSeen: now, step: 'Kod yazıyor', steps: [] }) as unknown as AgentSession;
  const kod = { id: 'kod', name: 'Kod' };

  it('oturumlar projeye göre toplanır, bekleyen önce; oturumu olmayan seçim sonda', () => {
    const list = projectList([s('1', 'blog', 'done'), s('2', 'api', 'running'), s('3', 'api', 'waiting_approval')], [{ project: 'site', apps: [kod] }, { project: 'blog', apps: [kod] }], now);
    expect(list.map(p => [p.name, p.tone, p.look, p.live, p.apps.length])).toEqual([['api', 'wait', true, true, 0], ['blog', 'done', false, true, 1], ['site', 'idle', false, false, 1]]);
    expect(list[0]!.detail).toBe('sohbet 3, 1 oturum daha');
  });

  it('adı bilinmeyen proje sohbetin adıyla görünür', () => {
    expect(projectList([s('1', '', 'running')], [], now)[0]).toMatchObject({ name: 'sohbet 1' });
  });

  it('en çok beş uygulama; seçili olanlar başta, yazınca süzülür', () => {
    expect(togglePin(['a', 'b', 'c', 'd', 'e'], 'f', 5)).toBeNull();
    const apps = ['Zoom', 'Kod', 'Çizim'].map(n => app(n));
    expect(pickRows(apps, ['Zoom'], '').map(a => a.name)).toEqual(['Zoom', 'Çizim', 'Kod']);
    expect(pickRows(apps, ['Zoom'], 'ko').map(a => a.name)).toEqual(['Kod']);
  });

  it('aramada proje satırı; AI kapalıyken liste boş gelir', () => {
    const projects = projectList([s('1', 'zodyvel', 'running')], [], now);
    expect(searchRows('zodyv', [], { max: 8, ai: true, projects })[0]).toMatchObject({ kind: 'project', id: 'zodyvel' });
  });
});

describe('Güç menüsü', () => {
  it('kilitle, uyku ve hazırda beklet hemen; oturumu kapat, yeniden başlat ve kapat ikinci tıklamada', () => {
    expect(POWER.filter(p => p.ask).map(p => p.id)).toEqual(['dock', 'signout', 'restart', 'shutdown']);
    for (const { id, ask } of POWER) expect(pressPower(null, id, 0).run).toBe(!ask);
    const first = pressPower(null, 'shutdown', 0);
    expect(pressPower(first.armed, 'shutdown', CONFIRM_AFTER)).toEqual({ run: true, armed: null });
  });

  it('Dock’u kapat yalnız Dock açıkken görünür ve ikinci tıklama ister', () => {
    expect(powerItems(true, true).map(p => p.id)).toEqual(['dock', 'lock', 'sleep', 'hibernate', 'signout', 'restart', 'shutdown']);
    expect(powerItems(false, true).map(p => p.id)).toEqual(['lock', 'sleep', 'hibernate', 'signout', 'restart', 'shutdown']);
    const first = pressPower(null, 'dock', 0);
    expect(first.run).toBe(false);
    expect(pressPower(first.armed, 'dock', 200).run).toBe(false);
    expect(pressPower(first.armed, 'shutdown', 5000).run).toBe(false);
    expect(pressPower(first.armed, 'dock', CONFIRM_AFTER).run).toBe(true);
  });

  it('Hazırda beklet yalnız Windows menüsünde açıksa var', () => {
    expect(powerItems(false, false).map(p => p.id)).toEqual(['lock', 'sleep', 'signout', 'restart', 'shutdown']);
  });

  it('çift tıklama onay sayılmaz, başka düğme onayı taşımaz', () => {
    const first = pressPower(null, 'shutdown', 0);
    const fast = pressPower(first.armed, 'shutdown', 200);
    expect(fast.run).toBe(false);
    expect(pressPower(fast.armed, 'shutdown', 500).run).toBe(true);
    expect(pressPower(first.armed, 'restart', 5000)).toEqual({ run: false, armed: { id: 'restart', at: 5000 } });
  });
});

describe('Başlat menüsünün camı', () => {
  it('Rust yalnız Sekmeler temasında cam sayıyor (start/mod.rs glass_on); temalar değişirse orası da değişmeli', () => {
    expect(THEME_DEFS.filter(t => t.glass).map(t => t.id)).toEqual(['tabs']);
  });

  it('örnek boyuyla gelir; boş ya da eksikse çizilmez', () => {
    const bytes = [1, 0, 0, 0, 2, 0, 0, 0, 9, 8, 7, 255, 1, 2, 3, 255];
    const shot = readShot(new Uint8Array(bytes).buffer);
    expect([shot?.w, shot?.h, [...shot!.rgba]]).toEqual([1, 2, bytes.slice(8)]);
    // Yedek IPC yolunda bayt dizisi düz dizi olarak gelir.
    expect(readShot(bytes)?.h).toBe(2);
    expect(readShot(new ArrayBuffer(0))).toBeNull();
    expect(readShot(bytes.slice(0, 12))).toBeNull();
    expect(readShot(undefined)).toBeNull();
  });
});

describe('Bandın haftası', () => {
  it('pazartesiden başlar, ay sonunu geçer', () => {
    expect(week(new Date(2026, 11, 31)).map(d => d.day)).toEqual([28, 29, 30, 31, 1, 2, 3]);
    const sunday = week(new Date(2026, 11, 27));
    expect(sunday.map(d => d.day)).toEqual([21, 22, 23, 24, 25, 26, 27]);
    expect(sunday.findIndex(d => d.today)).toBe(6);
  });
});
