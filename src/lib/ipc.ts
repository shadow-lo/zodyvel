import { invoke } from '@tauri-apps/api/core';
import { emit, listen } from '@tauri-apps/api/event';

/** Tarayıcı önizlemesinde (pnpm dev) Tauri yoktur; çağrılar sessizce atlanır. */
export const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export async function call<T = void>(cmd: string, args?: Record<string, unknown>): Promise<T | undefined> {
  if (!inTauri) return undefined;
  try {
    return await invoke<T>(cmd, args);
  } catch (error) {
    console.warn(`${cmd} başarısız`, error);
    return undefined;
  }
}

/** Hata mesajını çağırana ileten sürüm (ör. "Bu istek artık geçerli değil."). */
export async function callOrThrow<T = void>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!inTauri) throw new Error('Tauri dışında çalışıyor');
  return invoke<T>(cmd, args);
}

/** Ham gövdeli çağrı (büyük dosya JSON dizisine çevrilmeden gider); başlık değerleri ASCII olmalı. */
export async function callRaw<T = void>(cmd: string, body: Uint8Array, headers: Record<string, string>): Promise<T> {
  if (!inTauri) throw new Error('Tauri dışında çalışıyor');
  return invoke<T>(cmd, body, { headers });
}

export function on<T>(event: string, handler: (payload: T) => void): () => void {
  if (!inTauri) return () => {};
  const off = listen<T>(event, e => handler(e.payload));
  return () => void off.then(stop => stop());
}

/** Zodyvel'in diğer pencerelerine olay (ör. Dock ile kendi paneli arasında seçim). */
export function send(event: string, payload?: unknown): void {
  if (inTauri) void emit(event, payload);
}
