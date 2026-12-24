import { describe, expect, it, vi } from 'vitest';
import { Greeter } from '../src/island/greeter.svelte';
import { WAKE_ASK, WAKE_HI } from '../src/lib/peek';
import { TREE_SIZE } from '../src/lib/tree';

// Analiz Y1 (05.12.2026): Kokpit uyanışı çentiğin canlı hapının (boş gözler, müzik, çalışan ajan) önüne geçer;
// yalnız gerçek bildirim (onay/bitti, OSD, uzaktan kontrol) onu böler.
describe('Kokpit uyanışı ve çentik', () => {
  const wake = (ask = false) => {
    const g = new Greeter(() => {});
    g.greeting = 'wake';
    g.wakeAsk = ask;
    return g;
  };

  it('boş hap ya da müzik varken (notice=true, urgent=false) uyanış boyu döner', () => {
    expect(wake().size(0, true, false)).toEqual(WAKE_HI);
    expect(wake(true).size(0, true, false)).toEqual(WAKE_ASK);
  });

  it('gerçek bildirim ya da açık ada uyanışın önüne geçer', () => {
    expect(wake().size(0, true, true)).toBeNull();
    expect(wake().size(1, false, false)).toBeNull();
  });

  it('uyanışta şeride gelmek mini açmaz; gerçek bildirim varsa Island karşılar', () => {
    expect(wake().enter(140, true, false)).toBe(true);
    expect(wake().enter(140, true, true)).toBe(false);
  });

  it('eski çağrı biçimi (urgent verilmezse notice) değişmedi', () => {
    expect(wake().size(0, true)).toBeNull();
    expect(wake().size(0, false)).toEqual(WAKE_HI);
  });
});

describe('Noel ağacı', () => {
  const tree = () => {
    const g = new Greeter(() => {});
    g.greeting = 'tree';
    return g;
  };

  it('müzik hapının önüne geçer; acil durumda, açık adada ve Dock’ta çizilmez', () => {
    expect(tree().size(0, true, false)).toEqual(TREE_SIZE);
    expect(tree().size(0, true, true)).toBeNull();
    expect(tree().size(1, false, false)).toBeNull();
    expect(tree().size(0, false, false, true)).toBeNull();
  });

  it('üzerine gelmek mini açmaz', () => {
    expect(tree().enter(140, true, false)).toBe(true);
  });

  it('süresi dolunca kapanır; erken kapatılınca eski süre sonrakini kesmez', () => {
    vi.useFakeTimers();
    const g = new Greeter(() => {});
    g.tree(1000);
    vi.advanceTimersByTime(900);
    expect(g.greeting).toBe('tree');
    g.endTree();
    expect(g.greeting).toBeNull();
    g.tree(1000);
    vi.advanceTimersByTime(900);
    expect(g.greeting).toBe('tree');
    vi.advanceTimersByTime(200);
    expect(g.greeting).toBeNull();
    vi.useRealTimers();
  });
});
