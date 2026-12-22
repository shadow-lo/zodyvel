// Isıtma çizimi (Island.svelte, ada kapalıyken görünmeden kurulan ekranlar) bağlamı. Isıtmada kurulan ekran
// IPC yapmasın (depo taraması, kayıt okuma): yalnız bileşen kodu ve stil ısınsın (derin analiz 4-O5).
import { getContext, setContext } from 'svelte';

const WARM = Symbol('warm');

/** Isıtma sarmalayıcısı (`island/parts/Warm.svelte`) çağırır. */
export const markWarm = () => setContext(WARM, true);

/** Bileşen ısıtma çiziminde mi kuruluyor (bileşen başlatılırken çağrılmalı). */
export const isWarm = (): boolean => getContext<boolean | undefined>(WARM) === true;
