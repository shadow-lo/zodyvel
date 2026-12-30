import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { PANEL_LOOKS, panelKind, panelLookOf, panelTile, pressOf } from '../src/dock/panel-kind';
import { agendaPanel, AI_LINES, aiPanel, trackAt, trackTime, type AiRow } from '../src/dock/panel-view';
import { lookOf, TILE_IDS } from '../src/dock/tiles';
import type { CalEvent } from '../src/lib/types';

const rust = readFileSync('src-tauri/src/dock/mod.rs', 'utf8');

describe('karo paneli: ayar ve tür', () => {
  it('varsayılan dolgulu, bilinmeyen değer varsayılana döner', () => {
    expect(panelLookOf(undefined)).toBe('filled');
    expect(panelLookOf('cards')).toBe('cards');
    expect(panelLookOf('cam')).toBe('filled');
  });
  it('görünüm ve tür adları Rust ile aynı', () => {
    expect(rust).toContain(`PANEL_LOOKS: [&str; 2] = [${PANEL_LOOKS.map(l => `"${l}"`).join(', ')}]`);
    expect(rust).toContain('TILE_PANEL: (&str, f64, f64) = ("w-", 320.0');
  });
  it('her karonun kendi türü var; diğer panellerle karışmaz', () => {
    for (const id of TILE_IDS) expect(panelTile(panelKind(id))).toBe(id);
    for (const kind of ['calendar', 'tiles', 'tray', 'volume', 'w-', 'w-yok', '']) expect(panelTile(kind)).toBeNull();
  });
});

describe('karoya basınca', () => {
  it('ayarlanmamış dokuz widget da kendi panelini açar', () => {
    for (const id of TILE_IDS) expect(pressOf(id, lookOf({}, id), true)).toBe('panel');
  });
  it('widget kendi işine ayarlıysa onu yapar', () => {
    expect(pressOf('water', { act: true }, false)).toBe('drink');
    expect(pressOf('system', { act: true }, false)).toBe('taskmgr');
    expect(pressOf('ai', { act: true }, false)).toBe('session');
    expect(pressOf('calendar', { act: true }, false)).toBe('calendar');
    expect(pressOf('music', { act: true }, true)).toBe('toggle');
  });
  it('işi olmayan widget ve çalmayan müzik panel açar', () => {
    expect(pressOf('weather', { act: true }, true)).toBe('panel');
    expect(pressOf('music', { act: true }, false)).toBe('panel');
  });
});

describe('Zody paneli', () => {
  const now = 1_000_000_000;
  const row = (key: number, status: AiRow['status'], extra: Partial<AiRow> = {}): AiRow => ({ key, no: key, status, statusSince: now - 120_000, lastSeen: now, holding: false, busy: true, ...extra });
  it('onay bekleyen en üstte, düğmesi öne çıkar', () => {
    const p = aiPanel([row(1, 'running'), row(2, 'waiting_approval'), row(3, 'done')], now);
    expect(p.lines[0]).toMatchObject({ key: 2, no: 2, asks: true, tone: 'wait' });
    expect(p.lines.find(l => l.key === 1)).toMatchObject({ asks: false, tone: 'work' });
    expect(p.zody).toMatchObject({ approvals: 1, sessions: 3 });
  });
  it('uzun süre sessiz kalan "çalışıyor" beklemeye döner, süren işte dönmez', () => {
    const quiet = { lastSeen: now - 30 * 60_000 };
    expect(aiPanel([row(1, 'running', { ...quiet, busy: false })], now).lines[0]!.tone).not.toBe('work');
    expect(aiPanel([row(1, 'running', { lastSeen: now })], now).lines[0]!.tone).toBe('work');
  });
  it('fazla oturum sayıyla söylenir, oturum yokken satır yok', () => {
    expect(aiPanel(Array.from({ length: AI_LINES + 2 }, (_, i) => row(i + 1, 'running')), now)).toMatchObject({ more: 2 });
    expect(aiPanel([], now)).toMatchObject({ lines: [], more: 0 });
  });
  it('panelin bileşenleri oturum adı, proje ya da onay okumaz', () => {
    const text = readFileSync('src/dock/flyout/panels/Ai.svelte', 'utf8') + readFileSync('src/dock/flyout/WidgetPanel.svelte', 'utf8');
    expect(text).not.toMatch(/\.project|\.title\b(?!})|widgets_agents|agents:\/\/|approvals_/);
    const allowed = readFileSync('src-tauri/capabilities/dock-flyout.json', 'utf8');
    for (const name of ['widgets-agents', 'agents-focus', 'agents-snapshot', 'widgets-note', 'widgets-typing']) expect(allowed).not.toContain(`allow-${name}"`);
    expect(allowed).toContain('allow-dock-ai-go');
  });
});

describe('Ajanda paneli', () => {
  const now = new Date(2026, 11, 27, 10, 0).getTime();
  const plan = (id: number, date: string, time: string | null, title: string): CalEvent => ({ id, date, time, minutes: 30, title }) as CalEvent;
  it('sıradaki plan üstte, kalanlar ve yarın altta', () => {
    const p = agendaPanel(now, [plan(1, '2026-12-27', '11:00', 'Toplantı'), plan(2, '2026-12-27', '15:00', 'Spor'), plan(3, '2026-12-28', '09:00', 'Kargo')]);
    expect(p).toMatchObject({ day: 27, weekday: 'Pazar', month: 'Aralık 2026' });
    expect(p.lead?.title).toBe('Toplantı');
    expect(p.later.map(l => l.title)).toEqual(['Spor']);
    expect(p.tomorrow.map(l => l.title)).toEqual(['Kargo']);
  });
  it('plan yokken satır uydurulmaz', () => {
    expect(agendaPanel(now, [])).toMatchObject({ lead: null, later: [], tomorrow: [] });
  });
  it('bugün boşsa üstte yazan plan yarında yinelenmez', () => {
    const p = agendaPanel(now, [plan(3, '2026-12-28', '09:00', 'Kargo')]);
    expect(p.lead?.title).toBe('Kargo');
    expect(p.tomorrow).toEqual([]);
  });
});

describe('Müzik paneli', () => {
  const m = { playing: true, positionMs: 10_000, durationMs: 60_000, updatedAt: 1000 };
  it('çalarken ilerler, duraklayınca durur, sonu geçmez', () => {
    expect(trackAt(m, 6000)).toBe(15_000);
    expect(trackAt({ ...m, playing: false }, 6000)).toBe(10_000);
    expect(trackAt(m, 10_000_000)).toBe(60_000);
  });
  it('süre yazısı', () => {
    expect(trackTime(245_000)).toBe('4:05');
    expect(trackTime(3_845_000)).toBe('1:04:05');
    expect(trackTime(-5)).toBe('0:00');
  });
});
