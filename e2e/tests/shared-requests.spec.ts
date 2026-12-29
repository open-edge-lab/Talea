import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { Service, TestHosting } from '../support/hosting.ts';
import { collectErrors, commitRow, detailsOf } from '../support/interface.ts';
import { TestRepository } from '../support/repository.ts';
import { expect, test } from '../support/shell.ts';

test.use({
  environment: async ({ hosting }, use) => {
    await use(hosting.environment);
  },
});

// Sono percorsi interi: accesso, clone, e tutto ciò che viene dopo.
test.setTimeout(150_000);
/** Per ciò che avvia molti comandi uno dopo l'altro. */
const LONG = { timeout: 40_000 };

/** Accanto a questo repository si clona il progetto. */
let around: TestRepository;
test.beforeEach(() => {
  around = new TestRepository('accanto');
});
test.afterEach(async () => {
  await around.remove();
});

/** Collega l'account di Giulia con un codice, come farebbe lei sul sito. */
async function connect(page: Page, hosting: TestHosting, service: Service): Promise<void> {
  const name = service === 'github' ? 'GitHub' : 'GitLab';
  await page.getByRole('button', { name: 'Nessun account collegato' }).click();
  await page.getByRole('button', { name: `Collega ${name}…` }).click();
  const shown = await page.locator('.sign-in-code').textContent();
  await hosting.confirm(service, shown?.split(': ').at(-1) ?? '', 'giulia');
  await expect(page.getByRole('button', { name: 'Account collegati' })).toBeVisible();
}

/** Sceglie il progetto fra i suoi. È privato: git si fa riconoscere con l'account collegato. */
async function clone(page: Page): Promise<string> {
  await page.getByRole('button', { name: 'Clona un repository…' }).click();
  await page.getByRole('option', { name: /^serra\/firmware/ }).click();
  await page.getByLabel('Dentro la cartella').fill(around.parent);
  await page.getByRole('button', { name: 'Clona', exact: true }).click();
  await expect(page.getByTestId('head')).toHaveText('main', LONG);
  return join(around.parent, 'firmware');
}

test('a request is read, tried and merged', async ({ hosting, openInterface }) => {
  const page = await openInterface(around);
  const errors = collectErrors(page);
  await connect(page, hosting, 'github');
  await clone(page);

  // Le immagini arrivano dal servizio, e la pagina riesce a mostrarle. Bruno ha scritto tutti e quattro i commit.
  const request = page.getByRole('button', { name: /Group notifications/ });
  const picture = request.locator('img');
  await expect(picture).toBeVisible(LONG);
  const width = await picture.evaluate((image: HTMLImageElement) => image.naturalWidth);
  expect(width).toBeGreaterThan(0);
  await expect(page.locator('.graph-author img')).toHaveCount(4);

  await request.click();
  const details = detailsOf(page);
  await expect(
    details.getByText('With more than one greenhouse the phone kept ringing.'),
  ).toBeVisible();
  await details.getByTitle(/alerts\.txt/).click(LONG);
  await expect(page.getByText('TWO', { exact: true })).toBeVisible();
  await page.keyboard.press('Escape');

  await details.getByRole('button', { name: 'Provala: passa al branch' }).click();
  await expect(details.getByText('Stai lavorando su questo branch')).toBeVisible(LONG);
  await expect(page.getByTestId('head')).toHaveText('feature/alerts');

  await details.getByRole('button', { name: 'Approva' }).click();
  await expect(details.getByText('hai approvato')).toBeVisible();
  await details.getByRole('button', { name: 'Unisci…' }).click();
  const question = page.getByRole('dialog', { name: 'Unire feature/alerts in main?' });
  await question.getByRole('button', { name: 'Unisci' }).click();
  await expect(page.getByText(/^Pull request #12 unita in main/)).toBeVisible(LONG);
  expect(await hosting.isOpen('github', 12)).toBe(false);
  // L'unione è avvenuta là, e si vede già nel grafo.
  await expect(commitRow(page, 'Merge request 12')).toBeVisible();
  await expect(page.getByRole('button', { name: /Group notifications/ })).toHaveCount(0);
  expect(errors).toEqual([]);
});

test('a branch is proposed, and what is missing is sent first', async ({
  hosting,
  openInterface,
}) => {
  const page = await openInterface(around);
  const errors = collectErrors(page);
  await connect(page, hosting, 'gitlab');
  const folder = await clone(page);

  await page.getByRole('button', { name: 'Branch', exact: true }).click();
  const naming = page.getByRole('dialog');
  await naming.getByRole('textbox').fill('feature/pump');
  await naming.getByRole('button', { name: /^Crea/ }).click();
  await expect(page.getByTestId('head')).toHaveText('feature/pump', LONG);
  writeFileSync(join(folder, 'pump.txt'), 'on\n');
  const details = detailsOf(page);
  await commitRow(page, /^Modifiche locali/).click(LONG);
  await details.getByLabel('Titolo del commit').fill('Start the pump');
  await details.getByRole('button', { name: /^Commit/ }).click();
  await expect(commitRow(page, 'Start the pump')).toBeVisible(LONG);

  await page.getByRole('button', { name: 'Crea una merge request' }).click();
  const form = page.getByRole('dialog', { name: 'Nuova merge request' });
  await expect(form.getByLabel('Titolo')).toHaveValue('Start the pump');
  await form.getByLabel('Descrizione').fill('Because the plants are thirsty.');
  await form.getByLabel(/Bruno Conti/).check();
  await form.getByRole('button', { name: 'Crea', exact: true }).click();
  const publish = page.getByRole('dialog', { name: 'Pubblica feature/pump' });
  await publish.getByRole('button', { name: 'Pubblica' }).click(LONG);
  await expect(details.getByRole('heading', { name: 'Start the pump' })).toBeVisible(LONG);
  await expect(details.getByText('Because the plants are thirsty.')).toBeVisible();
  await expect(details.getByText('non ha ancora risposto')).toBeVisible();
  await expect(details.getByText('Stai lavorando su questo branch')).toBeVisible();
  expect(await hosting.branches('gitlab', 'serra/firmware')).toContain('feature/pump');
  expect(errors).toEqual([]);
});
