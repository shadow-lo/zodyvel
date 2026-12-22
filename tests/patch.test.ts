import { describe, expect, it } from 'vitest';
import { diffPatch } from '../src/lib/patch';

describe('diffPatch', () => {
  const base = { island: { sound: true, size: 100, welcomed: false }, apps: [{ id: 'a' }], brain: { access: 'mid' } };

  it('değişiklik yoksa null', () => {
    expect(diffPatch(base, structuredClone(base))).toBeNull();
  });

  it('yalnız değişen iç alan', () => {
    const next = structuredClone(base);
    next.island.welcomed = true;
    expect(diffPatch(base, next)).toEqual({ island: { welcomed: true } });
  });

  it('dizi bütün olarak gider', () => {
    const next = structuredClone(base);
    next.apps.push({ id: 'b' });
    expect(diffPatch(base, next)).toEqual({ apps: [{ id: 'a' }, { id: 'b' }] });
  });

  it('null ve yeni alan', () => {
    const b = { island: { lastSeenVersion: '0.9.0' as string | null } };
    expect(diffPatch(b, { island: { lastSeenVersion: null } })).toEqual({ island: { lastSeenVersion: null } });
    expect(diffPatch({ x: {} }, { x: { y: 1 } })).toEqual({ x: { y: 1 } });
  });
});
