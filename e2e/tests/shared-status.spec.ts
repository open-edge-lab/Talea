import { repositoryWithChanges, type TestRepository } from '../support/repository.ts';
import { expect, test } from '../support/shell.ts';

let repository: TestRepository;
test.beforeEach(() => {
  repository = repositoryWithChanges();
});
test.afterEach(() => repository.remove());

test('shows the branch and the changed files of a repository', async ({ openInterface }) => {
  const page = await openInterface(repository);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  page.on('console', (message) => {
    if (message.type() === 'error') {
      errors.push(message.text());
    }
  });

  await page.getByLabel('Cartella del repository').fill(repository.path);
  await page.getByRole('button', { name: 'Apri', exact: true }).click();

  await expect(page.getByRole('heading', { name: 'progetto è 🌱' })).toBeVisible();
  await expect(page.getByTestId('head')).toHaveText('main');
  const group = (title: string) => page.getByRole('region', { name: new RegExp(`^${title}`) });
  await expect(group('In stage')).toContainText('nome nuovo.txt (da old name.txt)');
  await expect(group('Non in stage')).toContainText('README.md');
  await expect(group('Non tracciati')).toContainText('note__b_appunti__b_.txt');

  repository.commit('Everything');
  await page.getByRole('button', { name: 'Aggiorna' }).click();
  await expect(page.getByText('Nessuna modifica')).toBeVisible();
  expect(errors).toEqual([]);
});

test('explains why a folder cannot be opened', async ({ openInterface }) => {
  const page = await openInterface(repository);

  await page.getByLabel('Cartella del repository').fill(repository.parent);
  await page.getByRole('button', { name: 'Apri', exact: true }).click();

  await expect(page.getByRole('alert')).toContainText('non c’è un repository Git');
});
