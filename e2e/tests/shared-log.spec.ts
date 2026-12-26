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
