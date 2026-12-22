import { describe, expect, it } from 'vitest';
import { themeOf } from '../src/lib/theme';

describe('ada camı', () => {
  it('cam yalnız Sekmeler temasında', () => {
    expect(themeOf('tabs').glass).toBe(true);
    expect(themeOf('zody').glass).toBe(false);
    expect(themeOf('cockpit').glass).toBe(false);
  });
});
