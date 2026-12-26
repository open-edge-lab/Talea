import { collectErrors, commitRow, detailsOf, openRepository } from '../support/interface.ts';
import { TestRepository } from '../support/repository.ts';
import { expect, test } from '../support/shell.ts';

let repository: TestRepository;
test.beforeEach(() => {
  repository = new TestRepository('modifiche');
  repository.write('README.md', 'first\n');
  repository.write('notes.txt', 'first\n');
  repository.commit('First commit');
  repository.write('README.md', 'second\n');
  repository.write('notes.txt', 'second\n');
});
test.afterEach(() => repository.remove());

test('stages, commits, undoes and discards', async ({ openInterface }) => {
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  const details = detailsOf(page);
  const group = (title: string) => details.getByRole('region', { name: new RegExp(`^${title}`) });

  await group('Non in stage').getByRole('button', { name: 'README.md' }).first().hover();
  await page.getByRole('button', { name: 'Metti in stage: README.md' }).click();
  await expect(group('In stage')).toContainText('README.md');
  await details.getByLabel('Titolo del commit').fill('Second commit');
  await details.getByLabel('Descrizione del commit').fill('Perché sì 🌱');
  await page.keyboard.press('Control+Enter');
  await expect(commitRow(page, 'Second commit')).toBeVisible();
  await expect(page.getByText('Commit creato')).toBeVisible();
  expect(repository.read(['log', '-1', '--format=%B'])).toBe('Second commit\n\nPerché sì 🌱');
  await expect(group('In stage')).not.toContainText('README.md');

  // Il messaggio torna nel riquadro, pronto per essere corretto.
  await page.getByRole('status').getByRole('button', { name: 'Annulla' }).click();
  await expect(commitRow(page, 'Second commit')).toHaveCount(0);
  await expect(details.getByLabel('Titolo del commit')).toHaveValue('Second commit');
  await expect(group('In stage')).toContainText('README.md');

  await details.getByRole('button', { name: 'Scarta tutto' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Scarta tutto' }).click();
  await expect(details).toContainText('Nessuna modifica');
  expect(repository.read(['status', '--porcelain'])).toBe('');
  await page.getByRole('button', { name: 'Annulla' }).first().click();
  await expect(group('In stage')).toContainText('README.md');
  await expect(group('Non in stage')).toContainText('notes.txt');
  expect(errors).toEqual([]);
});

test('stages and discards single lines', async ({ openInterface }) => {
  repository.write('README.md', 'zero\nfirst\nlast\n');
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  await detailsOf(page).getByRole('button', { name: 'README.md' }).first().click();
  const difference = page.getByRole('region', { name: 'Differenze' });

  await difference.getByRole('checkbox', { name: /last$/ }).click();
  await difference.getByRole('button', { name: 'Metti in stage', exact: true }).last().click();
  await expect(difference.getByRole('checkbox')).toHaveCount(1);
  expect(repository.read(['show', ':README.md'])).toBe('first\nlast');

  // Il blocco rimasto si scarta con i suoi comandi, senza sceglierne le righe.
  await difference.getByRole('checkbox', { name: /zero$/ }).hover();
  await difference.getByRole('button', { name: 'Scarta', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Scarta' }).click();
  await expect(page.getByText('Modifiche scartate')).toBeVisible();
  expect(repository.read(['status', '--porcelain', 'README.md'])).toBe('M  README.md');
  expect(errors).toEqual([]);
});

test('runs the hooks of a repository only after asking', async ({ openInterface }) => {
  repository.hook('pre-commit', "printf '\\033[31mtoo short\\033[0m\\n'; exit 1");
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  const details = detailsOf(page);

  await details.getByLabel('Titolo del commit').fill('Oops');
  await details.getByRole('button', { name: 'Commit di tutto' }).click();
  const question = page.getByRole('dialog', { name: 'Questo repository avvia dei suoi programmi' });
  await expect(question).toContainText('Prima di ogni commit');
  await expect(question).toContainText('.git/hooks/pre-commit');
  await question.getByRole('button', { name: 'Non modificare' }).click();
  await expect(question).toHaveCount(0);
  expect(repository.read(['status', '--porcelain'])).toBe(' M README.md\n M notes.txt'.trim());

  await details.getByRole('button', { name: 'Commit di tutto' }).click();
  await question.getByRole('button', { name: 'Mi fido, procedi' }).click();
  await expect(details.getByRole('alert')).toHaveText('Un hook ha rifiutato il commit:too short');
  // Ciò che era stato messo in stage per il commit torna fuori.
  await expect(details.getByRole('button', { name: 'Commit di tutto' })).toBeVisible();
  expect(repository.read(['log', '--format=%s'])).toBe('First commit');
  expect(errors).toEqual([]);
});
