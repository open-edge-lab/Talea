import { collectErrors, commitRow, detailsOf, openRepository } from '../support/interface.ts';
import { repositoryWithChanges, type TestRepository } from '../support/repository.ts';
import { expect, test } from '../support/shell.ts';

let repository: TestRepository;
test.beforeEach(() => {
  repository = repositoryWithChanges();
});
test.afterEach(() => repository.remove());

test('shows the branch and the changed files of a repository', async ({ openInterface }) => {
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);

  await expect(page.getByRole('button', { name: 'progetto è 🌱' })).toBeVisible();
  await expect(page.getByTestId('head')).toHaveText('main');
  await expect(commitRow(page, 'Modifiche locali: 3 file')).toBeVisible();
  const group = (title: string) => page.getByRole('region', { name: new RegExp(`^${title}`) });
  await expect(
    group('In stage').getByTitle('Rinominato: nome nuovo.txt (da old name.txt)'),
  ).toBeVisible();
  await expect(group('Non in stage')).toContainText('README.md');
  await expect(group('Non tracciati')).toContainText('note__b_appunti__b_.txt');

  await group('Non in stage').getByRole('button', { name: 'README.md' }).click();
  const difference = page.getByRole('region', { name: 'Differenze' });
  await expect(difference).toContainText('first');
  await expect(difference).toContainText('second');
  await page.keyboard.press('Escape');

  // Commit e file cambiati da un altro programma compaiono da soli.
  repository.commit('Everything');
  await expect(commitRow(page, 'Everything')).toBeVisible();
  await expect(detailsOf(page)).toContainText('Nessuna modifica');
  repository.write('later.txt', 'later\n');
  await expect(group('Non tracciati')).toContainText('later.txt');
  expect(errors).toEqual([]);
});

test('explains why a folder cannot be opened', async ({ openInterface }) => {
  const page = await openInterface(repository);
  await openRepository(page, repository.parent);
  await expect(page.getByRole('alert')).toContainText('non c’è un repository Git');
});
