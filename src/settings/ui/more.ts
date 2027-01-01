// "Diğer ayarlar (n)": içindeki satırlar kendini sayar; koşulu tutmayan satır çizilmediği için sayıya girmez.
import { getContext, onMount, setContext } from 'svelte';

const KEY = Symbol('diger-ayarlar');
type Add = (step: number) => void;

export const provideMore = (add: Add): void => void setContext(KEY, add);

/** Satır "Diğer ayarlar" içindeyse sayıya katar. */
export function useMore(): void {
  const add = getContext<Add | undefined>(KEY);
  if (!add) return;
  onMount(() => {
    add(1);
    return () => add(-1);
  });
}
