// Profil listesi: okuma ve geçiş. Ada (şerit) ve Ayarlar kullanır; ekleme ve silme yalnız Ayarlar'dadır
// (settings/profiles.svelte.ts), ada penceresinin o komutlara izni yoktur.
import { call, callOrThrow, inTauri, on } from '../lib/ipc';
import { data } from '../lib/store.svelte';
import { PRESETS, withPreset, type Profile, type Shown } from './model';

/** Tarayıcı önizlemesi için örnek liste (gerçek uygulamada Rust verir). */
function sample(): Shown {
  const live = { settings: data.settings, dock: { enabled: true, style: 'pill', size: 'large', theme: 'same' } };
  const list: Profile[] = [{ id: 1, name: 'Profil 1', ...live }, ...PRESETS.slice(0, 3).map((p, i) => ({ id: i + 2, name: p.name, ...withPreset(live, p.id) }))];
  return { active: 1, list };
}

export const listProfiles = async (): Promise<Shown | undefined> => (inTauri ? call<Shown>('profiles_get') : sample());

/** Bileşen kurulurken: listeyi ister, değişiklikleri izler. Dönen işlev izlemeyi bırakır. */
export function watchProfiles(set: (next: Shown) => void): () => void {
  void listProfiles().then(now => now && set(now));
  return on<Shown>('profiles://changed', set);
}

export const useProfile = (id: number): Promise<Shown> => callOrThrow<Shown>('profiles_use', { id });
