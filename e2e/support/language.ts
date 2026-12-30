import type { BrowserContext } from '@playwright/test';

/**
 * Le prove leggono i testi in italiano, ma Talea parte in inglese: si sceglie prima che la pagina si apra. Ciò che una
 * prova cambia nelle impostazioni resta.
 */
export async function speakItalian(context: BrowserContext): Promise<void> {
  await context.addInitScript(() => {
    if (localStorage.getItem('talea.language') === null) {
      localStorage.setItem('talea.language', 'it');
    }
  });
}
