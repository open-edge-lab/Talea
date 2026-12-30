import { test as base, type Page } from '@playwright/test';
import { TestHosting } from './hosting.ts';
import { speakItalian } from './language.ts';
import type { TestRepository } from './repository.ts';
import { TestService } from './service.ts';
import { TestWindow } from './window.ts';

type Opening = (repository: TestRepository, ...folders: readonly string[]) => Promise<Page>;

interface Shells {
  /** Variabili in più per il programma sotto prova. */
  readonly environment: Readonly<Record<string, string>>;
  /** GitHub e GitLab finti. Talea ci parla se la prova mette le loro variabili in `environment`. */
  readonly hosting: TestHosting;
  /** Finestra desktop, chiusa alla fine anche se la prova fallisce. */
  readonly desktopWindow: TestWindow;
  /**
   * Apre l'interfaccia già collegata al motore: nel browser o nella finestra, secondo la
   * configurazione. Così le stesse prove valgono per entrambe. `folders` sono altre cartelle in cui può entrare.
   */
  readonly openInterface: Opening;
  /** Un'altra copia di Talea, per un collega: sempre nel browser, perché la finestra è una sola. */
  readonly openForColleague: Opening;
}

export const test = base.extend<Shells>({
  environment: [{}, { option: true }],
  context: async ({ context }, use) => {
    await speakItalian(context);
    await use(context);
  },
  // biome-ignore lint/correctness/noEmptyPattern: Playwright ricava le dipendenze dal primo parametro
  hosting: async ({}, use) => {
    const hosting = await TestHosting.start();
    try {
      await use(hosting);
    } finally {
      await hosting.stop();
    }
  },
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
  openInterface: async ({ page, environment }, use, testInfo) => {
    const cleanup: (() => Promise<void>)[] = [];
    try {
      await use(async (repository, ...folders) => {
        if (testInfo.config.metadata.shell === 'desktop') {
          const window = await TestWindow.open(undefined, environment);
          cleanup.push(() => window.close());
          return window.page;
        }
        const service = await TestService.start([repository.parent, ...folders], environment);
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
  openForColleague: async ({ browser }, use) => {
    const cleanup: (() => Promise<void>)[] = [];
    try {
      await use(async (repository, ...folders) => {
        const service = await TestService.start([repository.parent, ...folders]);
        cleanup.push(() => service.stop());
        const context = await browser.newContext({ ignoreHTTPSErrors: true });
        cleanup.unshift(() => context.close());
        await speakItalian(context);
        const page = await context.newPage();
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
