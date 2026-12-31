import { describe, expect, it } from 'vitest';
import { GPU_ROWS, gpuLabel, systemWidget } from '../src/widgets/model';

describe('systemWidget', () => {
  it('null yük → null', () => expect(systemWidget(null)).toBeNull());

  it('CPU ve RAM yüzdesi, GPU yoksa satır yok', () => {
    const rows = systemWidget({ cpu: 34.4, ramUsedGb: 8.1, ramTotalGb: 15.8 })!;
    expect(rows.map(r => r.key)).toEqual(['cpu', 'ram']);
    expect(rows[0]!.value).toBe('%34');
    expect(rows[1]!.sub).toBe('8,1 / 15,8 GB');
  });

  it('iki kart: ayrı satır, VRAM alt satırda, sıcak eşik', () => {
    const rows = systemWidget({
      cpu: 1,
      ramUsedGb: 1,
      ramTotalGb: 16,
      gpus: [
        { name: 'NVIDIA GeForce RTX 4060 Laptop GPU', util: 95, vramUsedGb: 2.1, vramTotalGb: 8 },
        { name: 'Intel(R) UHD Graphics', util: 3, vramUsedGb: 0.3, vramTotalGb: 8 },
      ],
    })!;
    expect(rows.filter(r => r.key.startsWith('gpu'))).toHaveLength(GPU_ROWS);
    expect(rows[2]!.label).toBe('GPU 1');
    expect(rows[2]!.hot).toBe(true);
    expect(rows[2]!.sub).toBe('GeForce RTX 4060 Laptop · 2,1 / 8,0 GB VRAM');
    expect(rows[3]!.hot).toBe(false);
  });

  it('kart listesi yoksa sayaçtan tek GPU satırı; sınır dışı değerler kırpılır', () => {
    const rows = systemWidget({ cpu: 250, ramUsedGb: 1, ramTotalGb: 0, gpu: 40 })!;
    expect(rows[0]!.pct).toBe(100);
    expect(rows[1]!.pct).toBe(0);
    expect(rows[2]).toMatchObject({ key: 'gpu0', value: '%40' });
  });

  it('derece yalnız varsa; ısınma Rust\'tan', () => {
    const gpu = { name: 'RTX', util: 5, vramUsedGb: 0, vramTotalGb: 0 };
    const rows = systemWidget({ cpu: 1, cpuTemp: 61.6, ramUsedGb: 1, ramTotalGb: 16, gpus: [{ ...gpu, temp: 93, hot: true }, { ...gpu, noTemp: 'asleep' }] })!;
    expect(rows.map(r => [r.temp, r.heated])).toEqual([['62°', false], [undefined, undefined], ['93°', true], [undefined, undefined]]);
  });

  it('kart adı kısaltma', () => {
    expect(gpuLabel('AMD Radeon(TM) Graphics')).toBe('Radeon');
    expect(gpuLabel('Intel(R) UHD Graphics')).toBe('Intel UHD');
  });
});
