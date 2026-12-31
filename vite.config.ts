import { fileURLToPath, URL } from 'node:url';
import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { dil } from './scripts/dil/eklenti.mjs';

// Ada ve ayarlar ayrı sayfalar: ayarlar penceresi yalnız açıldığında yüklenir.
export default defineConfig({
  plugins: [dil(), svelte()],
  // Marka logoları yalnız ZODYVEL_LOGO=1 ile derlenir (Rust `logo` özelliğiyle birlikte); yayın derlemesine girmez.
  define: { __LOGO__: JSON.stringify(process.env.ZODYVEL_LOGO === '1') },
  clearScreen: false,
  server: { host: '127.0.0.1', port: 1420, strictPort: true },
  build: {
    target: 'es2022',
    cssCodeSplit: true,
    modulePreload: { polyfill: false },
    rollupOptions: {
      input: { island: 'index.html', settings: 'settings.html', update: 'update.html', frame: 'frame.html', ask: 'ask.html', cember: 'cember.html', start: 'start.html', widgets: 'widgets.html', 'widgets-drawer': 'widgets-drawer.html', dock: 'dock.html', flyout: 'flyout.html', preview: 'preview.html' },
    },
  },
  test: {
    include: ['tests/**/*.test.ts'],
    // Ada kabuğunu ekransız çalıştıran ortam (dosya başında: @vitest-environment ada).
    alias: { 'vitest-environment-ada': fileURLToPath(new URL('./tests/ada-ortam.ts', import.meta.url)) },
  },
});
