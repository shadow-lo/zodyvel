// Ada kabuğunu (shell/*.svelte.ts) ekran olmadan çalıştıran test ortamı: modüller tarayıcıdaki gibi derlenir
// ($effect gerçekten çalışır), pencere ve belge yerine en küçük karşılıkları konur. DOM çizilmez.
const noop = () => {};

export default {
  name: 'ada',
  viteEnvironment: 'client',
  setup(global: Record<string, unknown>) {
    const store = new Map<string, string>();
    const style = { setProperty: noop, removeProperty: noop };
    const added: Record<string, unknown> = {
      window: global,
      addEventListener: noop,
      removeEventListener: noop,
      matchMedia: () => ({ matches: false, addEventListener: noop, removeEventListener: noop }),
      getSelection: () => null,
      requestAnimationFrame: (run: () => void) => setTimeout(run, 16),
      cancelAnimationFrame: (id: number) => clearTimeout(id),
      document: { documentElement: { dataset: {}, style, classList: { toggle: noop, add: noop, remove: noop } }, querySelectorAll: () => [], addEventListener: noop, removeEventListener: noop, visibilityState: 'visible' },
      localStorage: { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, String(v)), removeItem: (k: string) => void store.delete(k), clear: () => store.clear() },
    };
    const before = new Map(Object.keys(added).map(k => [k, Object.getOwnPropertyDescriptor(global, k)]));
    for (const [k, value] of Object.entries(added)) Object.defineProperty(global, k, { value, configurable: true, writable: true });
    return {
      teardown() {
        for (const [k, d] of before) {
          if (d) Object.defineProperty(global, k, d);
          else delete global[k];
        }
      },
    };
  },
};
