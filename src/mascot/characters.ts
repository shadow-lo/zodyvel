// Tatlı Zody'ler: ekipteki karakterlerin kaydı (saf veri, testli). Çizim Character.svelte'de, hareketler moves.ts'de.
// Ortak imza koyu ekran ve parlayan göz; gövde, renk, göz ve hareket kişiye özel. Eskiz: ekip-menu.html.
// Codex, AI aracının mavi hâli. Her karakterin gerçek gözü olur, sembol göz yerine geçmez.

import type { ZodyMood } from '../lib/types';

export type CharacterId = 'zody' | 'claude' | 'codex' | 'other' | 'github' | 'mail' | 'music' | 'agenda';
/** Karakterin hâli: Zody'nin hâlleri ve "sana soruyor". */
export type CharacterMood = ZodyMood | 'question';

export interface Character {
  name: string;
  /** Gövde rengi (#rrggbb). */
  color: string;
  /** Göz rengi. */
  eye: string;
  /** Koyu ekran, 100 birimlik çizimde. */
  screen: { x: number; y: number; w: number; h: number; r: number };
  /** Sol gözün yeri; sağ göz bunun aynası (100 − eyeX). */
  eyeX: number;
}

export const CHARACTERS: Record<CharacterId, Character> = {
  zody: { name: 'Zody', color: '#8b7cff', eye: '#cfc8ff', screen: { x: 14, y: 24, w: 72, h: 56, r: 11 }, eyeX: 36 },
  claude: { name: 'Claude', color: '#f08a5d', eye: '#ffe0cc', screen: { x: 14, y: 27, w: 72, h: 53, r: 25 }, eyeX: 36 },
  codex: { name: 'Codex', color: '#3f8cff', eye: '#d3e7ff', screen: { x: 14, y: 27, w: 72, h: 53, r: 25 }, eyeX: 36 },
  other: { name: 'Diğer AI', color: '#58c93f', eye: '#dcffc4', screen: { x: 18, y: 28, w: 64, h: 52, r: 16 }, eyeX: 36 },
  github: { name: 'GitHub', color: '#c3cad9', eye: '#ffffff', screen: { x: 16, y: 29, w: 68, h: 51, r: 17 }, eyeX: 36 },
  mail: { name: 'Mail', color: '#f2453d', eye: '#ffd9d4', screen: { x: 12, y: 29, w: 76, h: 48, r: 8 }, eyeX: 36 },
  music: { name: 'Müzik', color: '#ff5fa8', eye: '#ffd1e6', screen: { x: 21, y: 27, w: 58, h: 53, r: 20 }, eyeX: 38 },
  agenda: { name: 'Ajanda', color: '#14b8a6', eye: '#c9fff5', screen: { x: 16, y: 37, w: 68, h: 43, r: 7 }, eyeX: 36 },
};

/** Ajanın karakteri: AI aracı ve Codex dışındaki her AI "Diğer AI". */
export function characterOf(tool: string): CharacterId {
  return tool === 'claude' || tool === 'codex' ? tool : 'other';
}

/** Haberin karakteri: planda Ajanda, oturumda o AI, geri kalanda Zody. */
export function noticeCharacter(tab: string, tool?: string): CharacterId {
  if (tab === 'agenda' || tab === 'mail' || tab === 'github' || tab === 'music') return tab;
  return tool ? characterOf(tool) : 'zody';
}

/** Rengi açar (t > 0) ya da koyultur (t < 0). */
export function shade(hex: string, t: number): string {
  const n = parseInt(hex.slice(1), 16);
  const f = (c: number) => Math.round(t >= 0 ? c + (255 - c) * t : c * (1 + t));
  return `rgb(${f(n >> 16)} ${f((n >> 8) & 255)} ${f(n & 255)})`;
}
