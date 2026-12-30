// Arama yan hapının saf mantığı (lib/calls.ts).
import { describe, expect, it } from 'vitest';
import { CARD_W, callTime, cardHeight, micOf, micTargets, oldest, pillWidth, place, union, withoutCalls, type Call } from '../src/lib/calls';

const call = (o: Partial<Call> = {}): Call => ({ app: 'discord', name: null, people: null, since: 0, mic: 'on', deaf: false, sure: true, can: ['mic', 'deaf', 'leave'], ...o });
const wa = (o: Partial<Call> = {}) => call({ app: 'whatsapp', deaf: null, can: ['mic'], ...o });
const WIN = { w: 740, h: 460 };

describe('haptaki mikrofon', () => {
  it('biri açıksa açık, bilinmeyen varken "kapalı" denmez', () => {
    expect(micOf([call(), wa({ mic: 'off' })])).toEqual({ mic: 'on', sure: true });
    expect(micOf([call({ mic: 'off' }), wa({ mic: 'off' })])).toEqual({ mic: 'off', sure: true });
    expect(micOf([call({ mic: null, sure: false }), wa({ mic: 'off' })])).toEqual({ mic: null, sure: false });
    expect(micOf([call({ mic: 'off', sure: false }), wa({ mic: 'off' })])).toEqual({ mic: 'off', sure: false });
  });
  it('açık olanları kapatır, hepsi kapalıysa hepsini açar', () => {
    expect(micTargets([call(), wa({ mic: 'off' })])).toEqual(['discord']);
    expect(micTargets([call(), wa()])).toEqual(['discord', 'whatsapp']);
    expect(micTargets([call({ mic: 'off' }), wa({ mic: 'off' })])).toEqual(['discord', 'whatsapp']);
  });
  it('bilinmeyen tek aramaya basılır, iki aramada biri bilinmiyorsa basılmaz', () => {
    expect(micTargets([call({ mic: null })])).toEqual(['discord']);
    expect(micTargets([call({ mic: null }), wa({ mic: 'off' })])).toEqual([]);
    expect(micTargets([call({ can: [] })])).toEqual([]);
  });
});

it('süre: saat gerekince eklenir, başlangıç bilinmiyorsa yazılmaz', () => {
  expect(callTime(0, 247_000)).toBe('4:07');
  expect(callTime(0, 3_847_000)).toBe('1:04:07');
  expect(callTime(5000, 0)).toBe('0:00');
  expect(callTime(null, 9)).toBe('');
  expect(oldest([call({ since: 9 }), wa({ since: 4 })])).toBe(4);
  expect(oldest([call({ since: null }), wa({ since: 4 })])).toBeNull();
});

it('mikrofon noktası adada görünen arama için yanmaz, başka uygulama ve kamera için yanar', () => {
  const use = (app: string, kind: 'mic' | 'camera' = 'mic') => ({ app, kind });
  const uses = [use('Discord'), use('WhatsApp.exe'), use('Zoom'), use('Discord', 'camera'), use('Discordia')];
  expect(withoutCalls(uses, [call(), wa()])).toEqual([use('Zoom'), use('Discord', 'camera'), use('Discordia')]);
  expect(withoutCalls(uses, [])).toBe(uses);
});

it('kart boyu: 28 + 9 + 40 bir arama, not 23, iki arama arası 21, kenarlar 20', () => {
  expect(cardHeight(1, 0)).toBe(97);
  expect(cardHeight(1, 1)).toBe(120);
  expect(cardHeight(2, 0)).toBe(195);
  expect(cardHeight(2, 2)).toBe(241);
});

describe('yer', () => {
  it('ana hapın 4 px sağında; kart pencereden taşmaz', () => {
    const at = place(200, 80, cardHeight(2, 1), WIN, false);
    expect(at.pill).toEqual({ x: 474, y: 0, w: 80, h: 27 });
    expect(at.card!.x + CARD_W).toBeLessThanOrEqual(740);
    expect(at.card!.y).toBeGreaterThan(27);
  });
  it('en geniş ana hapta (mini AI) da pencerenin içinde', () => {
    const w = pillWidth(2, '1:04:07');
    const { pill } = place(540, w, null, WIN, false);
    expect(pill.x + pill.w).toBeLessThanOrEqual(740);
  });
  it("Dock'ta altta; ana hap yokken en solda, kart üstte", () => {
    const at = place(0, 80, 58, WIN, true);
    expect(at.pill).toEqual({ x: 0, y: 433, w: 80, h: 27 });
    expect(at.card!.y + at.card!.h).toBeLessThan(at.pill.y);
  });
  it('kapsayan alan boş kutuyu saymaz', () => {
    expect(union([{ x: 0, y: 460, w: 0, h: 0 }, { x: 5, y: 10, w: 10, h: 5 }, null])).toEqual({ x: 5, y: 10, w: 10, h: 5 });
  });
});
