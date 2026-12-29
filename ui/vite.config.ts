import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';
import { compressedCopy } from './compressed-copy.ts';

export default defineConfig({
  plugins: [react(), tailwindcss(), compressedCopy('dist-compressed')],
  // La WebView di sistema e i browser aggiornati bastano: niente codice per versioni vecchie.
  build: {
    target: 'es2023',
    // Queste versioni conoscono `light-dark()`: convertirla impedirebbe di cambiare tema.
    cssTarget: ['chrome123', 'edge123', 'firefox120', 'safari17.5'],
    assetsInlineLimit: 0,
  },
  // Il thread che colora il codice scarica gli analizzatori uno alla volta, come la pagina.
  worker: { format: 'es' },
  server: {
    port: 5420,
    strictPort: true,
    // Il certificato del servizio locale non è di un'autorità riconosciuta da Node.
    proxy: { '/api': { target: 'https://localhost:7420', secure: false } },
  },
  test: {
    environment: 'jsdom',
    setupFiles: ['src/test-setup.ts'],
    restoreMocks: true,
    // Con il PC occupato una prova con molti clic può durare più dei cinque secondi consueti.
    testTimeout: 20_000,
  },
});
