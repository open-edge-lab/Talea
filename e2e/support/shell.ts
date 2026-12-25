import { test as base, type Page } from '@playwright/test';
import type { TestRepository } from './repository.ts';
import { TestService } from './service.ts';
import { TestWindow } from './window.ts';

interface Shells {
  /** Finestra desktop, chiusa alla fine anche se la prova fallisce. */
  readonly desktopWindow: TestWindow;
  /**
   * Apre l'interfaccia già collegata al motore: nel browser o nella finestra, secondo la
   * configurazione. Così le stesse prove valgono per entrambe.
   */
  readonly openInterface: (repository: TestRepository) => Promise<Page>;
}

export const test = base.extend<Shells>({
  // Playwright ricava le dipendenze dal primo parametro, che deve essere sempre scomposto.
  // biome-ignore lint/correctness/noEmptyPattern: vedi sopra
  desktopWindow: async ({}, use) => {
    const window = await TestWindow.open();
    try {
      await use(window);
    } finally {
      await window.close();
    }
  },
  openInterface: async ({ page }, use, testInfo) => {
    const cleanup: (() => Promise<void>)[] = [];
    try {
      await use(async (repository) => {
        if (testInfo.config.metadata.shell === 'desktop') {
          const window = await TestWindow.open();
          cleanup.push(() => window.close());
          return window.page;
        }
        const service = await TestService.start(repository.parent);
        cleanup.push(() => service.stop());
        await page.goto(service.signInLink());
        return page;
      });
    } finally {
      for (const close of cleanup) {
        await close();
      }
    }
  },
});

export { expect } from '@playwright/test';
