import { describe, expect, it } from 'vitest';
import { ASK_SIZE, cardSize, cardView, leftText, OPTS_H, plain, quickAnswer } from '../src/lib/notice-card';
import { readable } from '../src/lib/approval';
import { dropWhere, enqueue, lineUp, MAX_WAITING, noticeOf, rowOf, settleEntry, type Entry, type Incoming } from '../src/lib/notice-queue';
import type { ApprovalRequest } from '../src/lib/types';

const request = (id: string, over: Partial<ApprovalRequest> = {}): ApprovalRequest => ({
  id,
  sessionId: 's',
  tool: 'claude',
  project: 'Demo',
  kind: 'permission',
  action: 'Komut çalıştırmak istiyor',
  detail: 'pnpm test',
  questions: [],
  createdAt: 0,
  expiresAt: null,
  actionable: true,
  closedEarly: false,
  nativeOnly: false,
  full: null,
  clipped: false,
  risks: [],
  files: [],
  always: null,
  plan: null,
  demo: false,
  ...over,
});
const toast = (key: string, over: Partial<Incoming> = {}): Incoming => ({ id: key, src: { type: 'toast', toast: { key, mood: 'idle', title: key, detail: '', tab: 'pc' } }, ...over });
const done = (session: string, n: number): Incoming => ({
  id: `${session}-${n}`,
  src: { type: 'flash', event: { key: `${session}-${n}`, session, kind: 'done', tool: 'claude', project: `P${n}`, turnMs: null, files: 0 } },
});
const plan = (key: number): Incoming => ({ id: `event:${key}`, src: { type: 'event', due: { key, id: `e${key}`, title: `Plan ${key}`, more: 0 } as never } });
const push = (...items: Incoming[]) => items.reduce<Entry[]>((l, i) => enqueue(l, i), []);
const line = (entries: Entry[], approvals: ApprovalRequest[] = [], seen: string[] = [], now = 1000) =>
  lineUp({ entries, approvals, seen: new Set(seen), late: () => false, now });
const topId = (l: ReturnType<typeof line>) => (l.top?.kind === 'entry' ? l.top.entry.id : (l.top?.request.id ?? null));

describe('bildirim sırası', () => {
  it('art arda gelenler sıraya girer, geliş sırasıyla tek tek gösterilir, hiçbiri kaybolmaz', () => {
    let list = push(done('a', 1), done('b', 2), plan(3), toast('x:4'), done('c', 5));
    const shown: (string | null)[] = [];
    const counts: number[] = [];
    for (let l = line(list); l.top; l = line(list)) {
      shown.push(topId(l));
      counts.push(l.waiting);
      list = settleEntry(list, topId(l)!);
      if (shown.length > 10) throw new Error('sıra bitmiyor');
    }
    expect(shown).toEqual(['a-1', 'b-2', 'event:3', 'x:4', 'c-5']);
    expect(counts).toEqual([4, 3, 2, 1, 0]);
    // Kalıcı olan (plan) gösterildikten sonra oturur, silinmez.
    expect(list.map(e => [e.id, e.settled])).toEqual([['event:3', true]]);
  });

  it('gösterilirken yenisi gelirse ekrandaki değişmez', () => {
    let list = push(done('a', 1));
    list = enqueue(list, done('b', 2), 'a-1');
    expect(topId(line(list))).toBe('a-1');
    expect(line(list).waiting).toBe(1);
  });

  it('aynı kaynaktan çok gelirse sonuncuda birleşir, sayı doğru kalır', () => {
    let list: Entry[] = [];
    for (let i = 1; i <= 20; i++) list = enqueue(list, done('a', i), 'a-1');
    expect(list.length).toBe(MAX_WAITING + 1);
    expect(line(list).waiting).toBe(19);
    const last = list.at(-1)!;
    expect(last.id).toBe('a-20');
    expect(last.folded).toBe(16);
    expect(noticeOf(last).detail).toContain('+16 bildirim daha');
  });

  it('planlar ve başka kaynaklar birleşmez', () => {
    let list: Entry[] = [];
    for (let i = 1; i <= 10; i++) list = enqueue(list, plan(i), null);
    expect(line(list).waiting).toBe(9);
  });

  it('cevap bekleyen onay öne geçer, cevaplanana kadar kalır; araya giren bildirim sırasını bekler', () => {
    let list = push(done('a', 1));
    const asks = [request('r1'), request('r2')];
    expect(line(list, asks)).toMatchObject({ top: { kind: 'approval', request: { id: 'r1' } }, waiting: 2 });
    for (let i = 0; i < 5; i++) list = enqueue(list, done(`k${i}`, i));
    // Görülmüş olması cevap beklemesini değiştirmez.
    expect(topId(line(list, asks, ['r1', 'r2'], 9e12))).toBe('r1');
    expect(topId(line(list, asks.slice(1)))).toBe('r2');
    expect(topId(line(list))).toBe('a-1');
  });

  it('araca düşen istek kartı görüldüyse yeniden büyümez', () => {
    const ask = request('r', { actionable: false });
    expect(topId(line([], [ask]))).toBe('r');
    expect(line([], [ask], ['r']).top).toBeNull();
  });

  it('anlık not öne geçer, eskisinin yerini alır, gösterilemezse düşer', () => {
    const quick = (key: string) => toast(key, { front: true, staleAt: 5000 });
    const list = push(done('a', 1), quick('sound:1'), quick('sound:2'));
    expect(list.map(e => e.id)).toEqual(['a-1', 'sound:2']);
    expect(topId(line(list))).toBe('sound:2');
    expect(topId(line(list, [], [], 6000))).toBe('a-1');
  });

  it('aynı anahtar yerinde yenilenir', () => {
    const list = push(toast('water', { hold: 1 }), done('a', 1), toast('water', { hold: 2 }));
    expect(list.map(e => [e.id, e.hold])).toEqual([['water', 2], ['a-1', 4600]]);
  });

  it('öne alınan onayın da önüne geçer; liste satırı kim ve ne yazar', () => {
    const entries = push(done('a', 1), done('b', 2));
    const l = lineUp({ entries, approvals: [request('r1')], seen: new Set(), late: () => false, now: 0, first: 'b-2' });
    expect([topId(l), ...l.rest.map(t => rowOf(t).who)]).toEqual(['b-2', 'Demo', 'P1']);
    expect(rowOf(l.rest[0]!)).toMatchObject({ id: 'r1', text: 'pnpm test' });
    expect(l.waiting).toBe(2);
  });

  it('çıkarılacak yoksa liste aynı kalır', () => {
    const list = push(done('a', 1));
    expect(dropWhere(list, () => false)).toBe(list);
  });
});

describe('bildirim kartı', () => {
  const ask = (over: Partial<ApprovalRequest>) => {
    const r = request('r', over);
    const n = { key: 'r', mood: 'attention', title: 'Onay bekleniyor', detail: 'Claude · Demo', tab: 'ai', more: 0 } as const;
    return (fits = true) => cardView(n, r, fits);
  };
  const acts = (v: ReturnType<typeof cardView>) => v.buttons.map(b => b.act);

  it('komutun tamamı görünüyorsa Reddet ve Onayla ayrı düğmeler', () => {
    expect(ask({})()).toMatchObject({ say: 'Komut çalıştırmak istiyor', code: 'pnpm test' });
    expect(acts(ask({})())).toEqual(['deny', 'allow']);
  });

  it('görünmeyen bir şey onaylatılmaz: sığmayan, kısaltılmış, gizli karakterli, çok dosyalı', () => {
    expect(acts(ask({})(false))).toEqual(['deny', 'open']);
    expect(acts(ask({ detail: 'echo ok …' })())).toEqual(['deny', 'open']);
    expect(acts(ask({ detail: '' })())).toEqual(['deny', 'open']);
    expect(acts(ask({ detail: 'echo \u202egnp.exe' })())).toEqual(['deny', 'open']);
    expect(acts(ask({ detail: 'echo ok\nrm -rf x' })())).toEqual(['deny', 'open']);
    expect(readable(request('r', { files: [{}, {}] as never }))).toBe(false);
  });

  it('soru, plan ve araçta bekleyen istek adada açılır', () => {
    expect(acts(ask({ kind: 'question' })())).toEqual(['open']);
    expect(acts(ask({ kind: 'plan' })())).toEqual(['open']);
    expect(acts(ask({ actionable: false })())).toEqual(['open']);
  });

  it('Windows bildirimi: uygulama, gönderen, metin; işaretler olduğu gibi yazı kalır', () => {
    const n = { key: 'win:1', mood: 'idle', title: 'Ali\u200b', detail: '<b>merhaba</b>\n<img src=x>', tab: 'pc', more: 0, win: { id: 1, app: 'Discord', aumid: 'd' } } as const;
    expect(cardView(n, null)).toMatchObject({ who: 'Discord', ctx: 'Ali', say: '<b>merhaba</b> <img src=x>', buttons: [{ act: 'open' }] });
    expect(cardView({ ...n, detail: '' }, null)).toMatchObject({ ctx: '', say: 'Ali' });
  });

  const q = (question: string, labels: string[], over = {}) => ({ question, header: '', multiSelect: false, options: labels.map(label => ({ label, description: '' })), ...over }) as never;
  const question = (...questions: never[]) => request('q', { kind: 'question', questions });

  it('kısa soru kartta cevaplanır, uzun seçenekler alta iner', () => {
    const short = question(q('Hangi veritabanını kullanayım?', ['SQLite', 'Postgres']));
    expect(quickAnswer(short)).toMatchObject({ below: false });
    const v = ask({ kind: 'question', questions: short.questions })();
    expect(v).toMatchObject({ who: 'Demo', say: 'Hangi veritabanını kullanayım?', below: false });
    expect(v.buttons.map(b => [b.act, b.value, Boolean(b.plain)])).toEqual([['answer', 'SQLite', false], ['answer', 'Postgres', true]]);
    const long = question(q('Hangisi?', ['Olduğu gibi bırak', 'Yeniden yaz', 'Sonra sor']));
    expect(quickAnswer(long)).toMatchObject({ below: true });
    expect(cardSize({} as never, long)).toEqual({ w: ASK_SIZE.w, h: ASK_SIZE.h + OPTS_H });
  });

  it('karta sığmayan ya da tek dokunuşla cevaplanamayan soru adada açılır', () => {
    const two = q('Bir?', ['a', 'b']);
    for (const r of [question(two, two), question(q('Bir?', ['a', 'b'], { multiSelect: true })), question(q('x'.repeat(120), ['a', 'b'])), question(q('Bir?', ['a'.repeat(40), 'b'.repeat(40)])), question(q('Bir?', ['a\u202eb', 'c'])), { ...question(two), actionable: false }])
      expect(quickAnswer(r)).toBeNull();
  });

  it('kalan süre dakika ve saniye yazar, bitince araca döner', () => {
    expect([90_000, 89_100, 9_000, 0, -5].map(ms => leftText(ms + 1000, 1000))).toEqual(['1:30 içinde', '1:30 içinde', '0:09 içinde', 'araçta bekliyor', 'araçta bekliyor']);
    expect(leftText(null, 0)).toBe('');
  });

  it('biten iş kartı projeyi ve ne olduğunu yazar; Yaz yalnız yazılabilen oturumda', () => {
    const e = { key: 'k', session: 's', kind: 'done', tool: 'claude', project: 'zodyvel', turnMs: 14 * 60_000, files: 3, said: 'Giriş hatası düzeldi, 12 test geçti' } as const;
    const n = noticeOf(push({ id: 'k', src: { type: 'flash', event: e } })[0]!, { warm: true, doneSummary: true });
    expect(cardView(n, null)).toMatchObject({ who: 'zodyvel', ctx: '14 dk · 3 dosya', say: e.said, buttons: [{ label: 'Farkı gör' }] });
    expect(cardView(n, null, true, true).buttons.map(b => b.label)).toEqual(['Yaz', 'Farkı gör']);
    expect(cardView({ ...n, mood: 'error', ai: { ...n.ai!, said: '' } }, null)).toMatchObject({ say: n.title, buttons: [{ label: 'Hatayı aç' }] });
  });

  it('kısa notta düğme yok', () => {
    expect(cardView({ key: 'q', mood: 'idle', title: 'Sesler kapalı', detail: '', tab: 'pc', more: 0, quick: true }, null).buttons).toEqual([]);
    expect(plain(' a \t\n b ')).toBe('a b');
  });
});
