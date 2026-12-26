import { defineConfig } from '@playwright/test';

/** Prove dell'interfaccia nel browser, sul servizio vero. */
export default defineConfig({
  testDir: './tests',
  testMatch: ['web*.spec.ts', 'shared*.spec.ts'],
  outputDir: './.artifacts/web',
  fullyParallel: true,
  forbidOnly: process.env.CI !== undefined,
  reporter: [['list']],
  timeout: 60_000,
  // Ogni modifica avvia parecchi comandi di git: con il PC occupato ci vuole anche qualche secondo.
  expect: { timeout: 15_000 },
  use: {
    // Il certificato locale non è fra quelli attendibili del PC che esegue le prove.
    ignoreHTTPSErrors: true,
    locale: 'it-IT',
    screenshot: 'only-on-failure',
    trace: 'retain-on-failure',
  },
  metadata: { shell: 'browser' },
});
