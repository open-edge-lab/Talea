import type { Locator, Page } from '@playwright/test';
import { collectErrors, detailsOf, openRepository } from '../support/interface.ts';
import { TestRepository } from '../support/repository.ts';
import { expect, test } from '../support/shell.ts';

let repository: TestRepository;
test.beforeEach(() => {
  repository = new TestRepository('log');
  repository.write('README.md', 'first\n');
  repository.commit('First commit');
  repository.write('README.md', 'second\n');
});
test.afterEach(() => repository.remove());

test('shows the git commands while they run', async ({ openInterface }) => {
  repository.hook('pre-commit', "printf '\\033[31mtoo short\\033[0m\\n'; exit 1");
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  await page.getByRole('button', { name: 'Log', exact: true }).click();
  const log = page.getByRole('region', { name: 'Comandi Git eseguiti' });
  await expect(log).toContainText('Nessuna modifica finora');

  await detailsOf(page).getByLabel('Titolo del commit').fill('Second');
  await page.keyboard.press('Control+Enter');
  await page.getByRole('button', { name: 'Mi fido, procedi' }).click();
  // Il comando rifiutato resta aperto su ciò che ha risposto l'hook, senza i codici dei colori.
  const commit = log.getByRole('listitem').filter({ hasText: /^git commit/ });
  await expect(commit).toContainText('uscita 1');
  await expect(commit.getByText('too short', { exact: true })).toBeVisible();

  await expect(log.getByText(/^git status/)).toHaveCount(0);
  await log.getByRole('button', { name: 'Tutti' }).click();
  await expect(log.getByText(/^git status/).first()).toBeAttached();
  await log.getByRole('button', { name: 'Chiudi il log' }).click();
  await expect(log).toHaveCount(0);
  expect(errors).toEqual([]);
});

test('is resized, reduced to a bar and opened again', async ({ openInterface }) => {
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  await page.getByRole('button', { name: 'Log', exact: true }).click();
  const log = page.getByRole('region', { name: 'Comandi Git eseguiti' });
  const title = log.getByRole('button', { name: 'Comandi Git eseguiti' });
  await log.getByRole('button', { name: 'Tutti' }).click();
  const commands = log.getByRole('listitem');
  await expect(commands.last()).toBeInViewport();

  await dragEdge(page, -150);
  await expect.poll(() => heightOf(log)).toBe(390);
  // Anche quando si accorcia resta in vista l'ultimo comando.
  await dragEdge(page, 250);
  await expect.poll(() => heightOf(log)).toBe(140);
  await expect(commands.last()).toBeInViewport();

  await dragEdge(page, 400);
  await expect(title).toHaveAttribute('aria-expanded', 'false');
  await expect(commands).toHaveCount(0);
  await expect(log).toContainText('git status');
  await dragEdge(page, -200);
  await expect(title).toHaveAttribute('aria-expanded', 'true');
  const height = await heightOf(log);
  await title.click();
  await expect(title).toHaveAttribute('aria-expanded', 'false');

  // Al riavvio si ritrova com'era, e riaprendolo torna alto quanto prima.
  await page.reload();
  await openRepository(page, repository.path);
  await expect(title).toHaveAttribute('aria-expanded', 'false');
  await page.getByRole('button', { name: 'Log', exact: true }).click();
  await expect.poll(() => heightOf(log)).toBe(height);
  await expect(commands.last()).toBeInViewport();
  expect(errors).toEqual([]);
});

async function heightOf(log: Locator): Promise<number | undefined> {
  return (await log.boundingBox())?.height;
}

/** Trascina con il mouse il bordo in cima al log. */
async function dragEdge(page: Page, distance: number): Promise<void> {
  const box = await page.getByRole('separator', { name: 'Comandi Git eseguiti' }).boundingBox();
  if (box === null) {
    throw new Error('the edge of the log is not visible');
  }
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y + distance, { steps: 8 });
  await page.mouse.up();
}
