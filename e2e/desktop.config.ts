import { defineConfig } from '@playwright/test';

/** Prove dell'interfaccia nella finestra vera, attraverso WebView2: solo su Windows. */
export default defineConfig({
  testDir: './tests',
  testMatch: ['desktop*.spec.ts', 'shared*.spec.ts'],
  outputDir: './.artifacts/desktop',
  // La finestra è una sola: un secondo avvio riporterebbe in primo piano la prima.
  workers: 1,
  forbidOnly: process.env.CI !== undefined,
  reporter: [['list']],
  timeout: 60_000,
  // Ogni modifica avvia parecchi comandi di git: con il PC occupato ci vuole anche qualche secondo.
  expect: { timeout: 15_000 },
  metadata: { shell: 'desktop' },
});
