// Dock önizleme kartında orta tuş: yalnız orta tuş pencereyi kapatır.
import { describe, expect, it, vi } from 'vitest';
import { onMiddle } from '../src/dock/preview/slots';

const press = (button: number) => ({ button, preventDefault: vi.fn() }) as unknown as MouseEvent;

describe('önizleme kartında orta tuş', () => {
  it('orta tuş bir kez kapatır, otomatik kaydırmayı durdurur', () => {
    const run = vi.fn();
    const on = onMiddle(run);
    const down = press(1);
    on.onmousedown(down);
    expect(down.preventDefault).toHaveBeenCalled();
    expect(run).not.toHaveBeenCalled();
    on.onauxclick(press(1));
    expect(run).toHaveBeenCalledTimes(1);
  });

  it('sol, sağ ve yan tuşlar kapatmaz', () => {
    const run = vi.fn();
    const on = onMiddle(run);
    for (const button of [0, 2, 3, 4]) {
      const e = press(button);
      on.onmousedown(e);
      on.onauxclick(e);
      expect(e.preventDefault).not.toHaveBeenCalled();
    }
    expect(run).not.toHaveBeenCalled();
  });
});
