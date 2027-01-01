// Ayarlar penceresinin profil işleri: ekleme, ad, silme ve geri alma (Rust profiles.rs). Her işin sonunda Rust yeni
// listeyi verir ve adaya da yayar.
import { callOrThrow, inTauri } from '../lib/ipc';
import { useProfile, watchProfiles } from '../profiles/link';
import type { PresetId, Profile, Shown } from '../profiles/model';

const UNDO_MS = 12_000;

let now = $state.raw<Shown | null>(null);
let error = $state('');
/** Son silinenin adı; "Geri al" görünürken dolu. */
let gone = $state('');
let goneTimer: ReturnType<typeof setTimeout> | undefined;

export const list = (): Profile[] => now?.list ?? [];
/** Açık profil. */
export const here = (): Profile | undefined => now?.list.find(p => p.id === now!.active);
export const many = (): boolean => list().length > 1;
export const problem = (): string => error;
export const removed = (): string => gone;

export const watch = (): (() => void) => watchProfiles(next => (now = next));

async function act(job: () => Promise<Shown>): Promise<boolean> {
  if (!inTauri) return false;
  error = '';
  try {
    now = await job();
    return true;
  } catch (e) {
    error = String(e);
    return false;
  }
}

export function forget(): void {
  clearTimeout(goneTimer);
  gone = '';
}

export const use = (id: number) => act(() => useProfile(id));
export const rename = (id: number, name: string) => act(() => callOrThrow<Shown>('profiles_rename', { id, name }));

/** Yeni profil ve ona geçiş. `from`: kopyalanacak profil ya da hazır görünüm; boşsa şu anki görünüm. */
export function add(name: string, from: { copy?: number; preset?: PresetId } = {}): Promise<boolean> {
  forget();
  return act(() => callOrThrow<Shown>('profiles_add', { name, copy: from.copy ?? null, preset: from.preset ?? null }));
}

export async function remove(p: Profile): Promise<void> {
  forget();
  if (!(await act(() => callOrThrow<Shown>('profiles_remove', { id: p.id })))) return;
  gone = p.name;
  goneTimer = setTimeout(forget, UNDO_MS);
}

export function restore(): Promise<boolean> {
  forget();
  return act(() => callOrThrow<Shown>('profiles_restore'));
}
