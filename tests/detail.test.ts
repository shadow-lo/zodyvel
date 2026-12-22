import { describe, expect, it } from 'vitest';
import { demoAgents } from '../src/lib/demo';
import { withDetail } from '../src/lib/store.svelte';

describe('withDetail', () => {
  const [summary, other] = demoAgents();

  it('fills only the trimmed fields from the open session', () => {
    const full = { ...summary!, steps: [...summary!.steps, ...summary!.steps], lastReply: 'tam cevap', status: 'error' as const };
    const merged = withDetail({ ...summary!, lastReply: 'kısa' }, full);
    expect(merged.steps).toHaveLength(full.steps.length);
    expect(merged.lastReply).toBe('tam cevap');
    // Durum ve süreler özetten (canlı hesap orada).
    expect(merged.status).toBe(summary!.status);
  });

  it('ignores a detail of another session', () => {
    expect(withDetail(summary!, null)).toBe(summary);
    expect(withDetail(summary!, other!)).toBe(summary);
  });
});
