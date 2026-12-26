import { collectErrors, detailsOf, openRepository } from '../support/interface.ts';
import { repositoryWithFilter, type TestRepository } from '../support/repository.ts';
import { expect, test } from '../support/shell.ts';

let repository: TestRepository;
test.beforeEach(() => {
  repository = repositoryWithFilter();
});
test.afterEach(() => repository.remove());

test('runs the filters of a repository only while it is trusted', async ({ openInterface }) => {
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  const details = detailsOf(page);
  const changed = details.getByRole('button', { name: 'README.md' });
  await expect(changed).toBeVisible();
  await expect(details).toContainText('scelti dal repository:tr a-z A-Z');

  await details.getByRole('button', { name: 'Mi fido di questo repository' }).click();
  await expect(details).toContainText('Nessuna modifica');

  await page.getByRole('button', { name: 'con filtri' }).click();
  await page.getByRole('button', { name: 'Non fidarti più' }).click();
  await expect(changed).toBeVisible();
  expect(errors).toEqual([]);
});

test('offers the repositories opened before', async ({ openInterface }) => {
  const page = await openInterface(repository);
  await openRepository(page, repository.path);
  await expect(page.getByTestId('head')).toHaveText('main');

  await page.reload();
  await page.getByRole('button', { name: /^con filtri/ }).click();
  await expect(page.getByTestId('head')).toHaveText('main');

  await page.reload();
  const recent = page.getByRole('button', { name: /^con filtri/ });
  await recent.hover();
  await page.getByRole('button', { name: 'Togli dall’elenco: con filtri' }).click();
  await expect(recent).toHaveCount(0);
});
