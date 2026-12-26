import type { Locator, Page } from '@playwright/test';

/** Apre un repository dalla schermata iniziale. */
export async function openRepository(page: Page, path: string): Promise<void> {
  await page.getByLabel('Cartella del repository').fill(path);
  await page.getByRole('button', { name: 'Apri', exact: true }).click();
}

export function historyOf(page: Page): Locator {
  return page.getByRole('listbox', { name: 'Storia dei commit' });
}

export function commitRow(page: Page, subject: string | RegExp): Locator {
  return historyOf(page).getByRole('option').filter({ hasText: subject });
}

export function detailsOf(page: Page): Locator {
  return page.getByRole('complementary', { name: 'Dettaglio' });
}

/**
 * Il browser segnala da solo anche i rifiuti previsti, per esempio quando serve prima la fiducia
 * dell'utente. Che cosa ne fa l'interfaccia lo controlla ogni prova.
 */
const REFUSAL = 'the server responded with a status of 409';

/** Raccoglie gli errori della pagina: una prova che riesce non deve lasciarne. */
export function collectErrors(page: Page): readonly string[] {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  page.on('console', (message) => {
    if (message.type() === 'error' && message.text().includes(REFUSAL) === false) {
      errors.push(message.text());
    }
  });
  return errors;
}
