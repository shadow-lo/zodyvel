import { describe, expect, it } from 'vitest';
import { approvalText, readable, reveal, riskLine, riskSay } from '../src/lib/approval';
import { CARD_CODE, cardOf } from '../src/lib/cockpit';
import { cardView } from '../src/lib/notice-card';
import type { Notice } from '../src/lib/notice';
import type { AgentSession, ApprovalRequest, ApprovalRisk } from '../src/lib/types';

const ask = (over = {}) => ({ id: 'r', kind: 'permission' as const, actionable: true, action: 'Komut çalıştırmak istiyor', detail: 'ls', full: null, clipped: false, files: [], ...over });
const agent = { id: 'a', project: 'api', tool: 'claude', status: 'waiting_approval', statusSince: 0, changed: [] } as unknown as AgentSession;

describe('onay metni', () => {
  it('komutun tamamını satırlarıyla verir', () => {
    expect(approvalText({ detail: 'echo ok …', full: 'echo ok\r\nrm -rf x\n' })).toBe('echo ok\nrm -rf x');
    expect(approvalText({ detail: 'ls', full: null })).toBe('ls');
  });

  it('gizli karakterleri görünür yapar', () => {
    expect(reveal('rm \u202etxt.exe\u200b')).toBe('rm ⟨U+202E⟩txt.exe⟨U+200B⟩');
    expect(reveal('a\rb')).toBe('a⟨U+000D⟩b');
    expect(reveal('a\n\tb')).toBe('a\n\tb');
  });

  it('eksik görünen istek tek satırlık kartta onaylanamaz', () => {
    expect(readable(ask())).toBe(true);
    expect(readable(ask({ detail: 'echo ok …', full: 'echo ok\nrm -rf x' }))).toBe(false);
    expect(readable(ask({ full: 'ls\nrm -rf x' }))).toBe(false);
    expect(readable(ask({ clipped: true }))).toBe(false);
  });

  it('riskli istek küçük karttan ve Kokpit kartından onaylanamaz', () => {
    const r = ask({ project: 'api', tool: 'claude', risks: [{ kind: 'push', bulk: false, target: 'origin/main', outside: null, link: false, part: 'git push -f' }] });
    expect(readable(r)).toBe(false);
    expect(cardOf(agent, r)).toMatchObject({ action: 'open', approvalId: null });
    const card = cardView({ title: '', detail: '' } as Notice, r as unknown as ApprovalRequest);
    expect(card.buttons.map(b => b.act)).toEqual(['deny', 'open']);
    expect(card.say).toBe('Riskli komut: zorla push');
  });

  it('uyarı satırı ne olacağını ve gerçek hedefi söyler', () => {
    const risk = (over: Partial<ApprovalRisk>): ApprovalRisk => ({ kind: 'delete', bulk: true, target: 'C:\\a', outside: true, link: false, part: '', ...over });
    expect(riskLine(risk({}))).toEqual({ what: 'Proje dışında toplu silme', path: 'C:\\a', text: '' });
    expect(riskLine(risk({ outside: false })).what).toBe('Toplu silme');
    expect(riskLine(risk({ outside: null, target: '' }))).toMatchObject({ path: '', text: 'hedefi komuttan anlaşılmıyor' });
    expect(riskLine(risk({ kind: 'write', link: true }))).toMatchObject({ what: 'Bu dosya bir bağlantı. Gerçekte değişecek olan, proje dışında', path: 'C:\\a' });
    expect(riskLine(risk({ kind: 'push', target: 'origin/main' })).text).toBe('origin/main geçmişinin üstüne yazar');
    const say = (risks: ApprovalRisk[], files: ApprovalRequest['files'] = []) => riskSay({ risks, files });
    const file = [{ path: 'C:\\a', name: 'a', added: 1, removed: 0 }];
    expect(say([risk({}), risk({ kind: 'push' })])).toBe('Riskli komut: silme ve zorla push');
    expect(say([risk({ kind: 'write', link: true })], file)).toBe('Riskli dosya: bu bir bağlantı');
    expect(say([risk({ kind: 'write' })], file)).toBe('Riskli dosya: proje dışında');
  });

  it('Kokpit kartı yalnız sığan komuta "İzin ver" gösterir', () => {
    expect(cardOf(agent, ask()).action).toBe('allow');
    expect(cardOf(agent, ask({ detail: 'x'.repeat(CARD_CODE + 1) })).action).toBe('open');
    expect(cardOf(agent, ask({ detail: 'echo ok …', full: 'echo ok\nrm -rf x' }))).toMatchObject({ action: 'open', approvalId: null });
  });
});
