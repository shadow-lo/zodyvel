// Mikrofon ve kamera noktasının çizimi: dolu hapta ayraçla, boştaki hapta ve minimal çentikte gözlerin yanında.
import { describe, expect, it, vi } from 'vitest';
import { render } from 'svelte/server';

vi.mock('@tauri-apps/api/app', () => ({ getVersion: async () => '0.0.0' }));
import Notch from '../src/island/parts/Notch.svelte';
import NotchMinimal from '../src/island/parts/NotchMinimal.svelte';
import { musicItem, type NotchView } from '../src/lib/live';

const song = musicItem({ title: 'Şarkı', artist: 'Sanatçı', app: 'Spotify', playing: true } as never)!;
const IDLE: NotchView = { notice: null, lead: null, bubbles: [], idle: true };
const MUSIC: NotchView = { ...IDLE, lead: song, idle: false };
const on = { onopen: () => {}, onhover: () => {} };
const count = (html: string, what: string) => html.split(what).length - 1;

describe('nokta', () => {
  it('dolu hapın sonunda, ayraçtan sonra', () => {
    const { body } = render(Notch, { props: { view: MUSIC, pv: 'both', ...on } });
    expect(count(body, 'pv-dot')).toBe(1);
    expect(body).toContain('--pv-both');
    expect(body.lastIndexOf('class="vs')).toBeGreaterThan(-1);
    expect(body.lastIndexOf('class="vs')).toBeLessThan(body.indexOf('pv-dot'));
  });

  it('boştaki hapta ve minimal çentikte, ayraçsız', () => {
    for (const C of [Notch, NotchMinimal]) {
      const { body } = render(C, { props: { view: IDLE, pv: 'mic', ...on } });
      expect(count(body, 'pv-dot')).toBe(1);
      expect(body).toContain('--pv-mic');
      expect(body).not.toContain('class="vs');
    }
  });

  it('kullanım yokken ya da ayar kapalıyken çizilmez', () => {
    for (const C of [Notch, NotchMinimal]) for (const view of [IDLE, MUSIC]) expect(render(C, { props: { view, pv: null, ...on } }).body).not.toContain('pv-dot');
  });
});
