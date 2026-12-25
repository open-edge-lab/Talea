import { test as base, type Page } from '@playwright/test';
import type { TestRepository } from './repository.ts';
import { TestService } from './service.ts';
import { TestWindow } from './window.ts';

/** Apre l'interfaccia già collegata al motore, nel browser o nella finestra desktop. */
type OpenInterface = (repository: TestRepository) => Promise<Page>;

/**
 * Prove valide per entrambe le interfacce: la configurazione dice quale aprire, così desktop e
 * browser devono comportarsi allo stesso modo.
 */
export const test = base.extend<{ openInterface: OpenInterface }>({
  openInterface: async ({ page }, use, testInfo) => {
    const cleanup: (() => Promise<void>)[] = [];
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
    for (const close of cleanup) {
      await close();
    }
  },
});

export { expect } from '@playwright/test';
