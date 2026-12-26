import { collectErrors, commitRow, detailsOf, openRepository } from '../support/interface.ts';
import { TestRepository } from '../support/repository.ts';
import { expect, test } from '../support/shell.ts';

let repository: TestRepository;
test.beforeEach(() => {
  repository = new TestRepository('storia');
  const lines = (first: string) => `${first}\n2\n3\n4\n5\n6\n7\n8\n`;
  repository.write('shared.txt', lines('1'));
  repository.commit('First commit');
  repository.git(['switch', '--quiet', '--create', 'topic']);
  repository.write('shared.txt', lines('topic'));
  repository.write('topic.txt', 'topic\n');
  repository.commit('Topic work');
  repository.git(['switch', '--quiet', 'main']);
  repository.write('shared.txt', lines('main'));
  repository.commit('Main work');
});
test.afterEach(() => repository.remove());

test('merges a branch, resolves the conflict and goes back', async ({ openInterface }) => {
  repository.write('notes.txt', 'mine\n');
  const before = repository.read(['rev-parse', 'HEAD']);
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  const details = detailsOf(page);
  const references = page.getByRole('navigation', { name: 'Riferimenti' });

  await references.getByTitle('topic').click({ button: 'right' });
  await page.getByRole('menuitem', { name: /^Unisci topic in main/ }).click();
  await expect(page.getByText('Unione in pausa.').first()).toBeVisible();
  const complete = page.getByRole('button', { name: 'Completa l’unione' });
  await expect(complete).toBeDisabled();
  await expect(details).toContainText('cambiato da entrambi');

  await details.getByRole('button', { name: 'topic', exact: true }).click();
  await expect(details).toContainText('versione di topic');
  await complete.click();
  await expect(commitRow(page, /Merge branch 'topic'/)).toBeVisible();
  expect(repository.read(['show', 'HEAD:shared.txt'])).toContain('topic\n2');
  expect(repository.read(['status', '--porcelain'])).toBe('?? notes.txt');

  await page.getByRole('status').getByRole('button', { name: 'Annulla' }).click();
  await expect(commitRow(page, /Merge branch/)).toHaveCount(0);
  expect(repository.read(['rev-parse', 'HEAD'])).toBe(before);
  expect(errors).toEqual([]);
});

test('starts a rebase by dragging, and abandons it', async ({ openInterface }) => {
  const before = repository.read(['rev-parse', 'HEAD']);
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  const references = page.getByRole('navigation', { name: 'Riferimenti' });
  const branch = (name: string) =>
    references.locator('.reference').filter({ has: page.getByTitle(name, { exact: true }) });

  await branch('main').dragTo(branch('topic'));
  await page.getByRole('menuitem', { name: /^Fai partire main da topic/ }).click();
  await expect(page.getByText('Rebase in pausa, commit 1 di 1.').first()).toBeVisible();
  await page.getByRole('button', { name: 'Abbandona il rebase' }).click();
  const question = page.getByRole('dialog', { name: 'Abbandonare il rebase?' });
  await question.getByRole('button', { name: 'Abbandona il rebase' }).click();
  await expect(page.getByText('Operazione abbandonata')).toBeVisible();
  expect(repository.read(['branch', '--show-current'])).toBe('main');
  expect(repository.read(['rev-parse', 'HEAD'])).toBe(before);
  expect(errors).toEqual([]);
});

test('gives back the changes put aside for a merge that ended elsewhere', async ({
  openInterface,
}) => {
  const lines = (last: string) => `main\n2\n3\n4\n5\n6\n7\n${last}\n`;
  repository.write('shared.txt', lines('mine'));
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  const references = page.getByRole('navigation', { name: 'Riferimenti' });

  await references.getByTitle('topic').click({ button: 'right' });
  await page.getByRole('menuitem', { name: /^Unisci topic in main/ }).click();
  await page.getByRole('button', { name: 'Mettile da parte e procedi' }).click();
  await expect(page.getByText('Unione in pausa.').first()).toBeVisible();
  expect(repository.read(['stash', 'list'])).not.toBe('');
  // L'unione si conclude dal terminale, che delle modifiche messe da parte non sa nulla.
  repository.git(['checkout', '--quiet', '--theirs', 'shared.txt']);
  repository.git(['commit', '--quiet', '--all', '--message', 'Merged by hand']);

  await page.getByRole('button', { name: 'Riprendile' }).click();
  await expect(page.getByRole('button', { name: 'Riprendile' })).toHaveCount(0);
  await expect(page.getByText('Modifiche riprese')).toBeVisible();
  expect(repository.read(['show', 'HEAD:shared.txt'])).toContain('topic\n2');
  expect(repository.read(['diff', '--unified=0'])).toMatch(/-8\n\+mine$/);
  expect(repository.read(['stash', 'list'])).toBe('');
  expect(errors).toEqual([]);
});

test('copies a commit and goes back to an older one', async ({ openInterface }) => {
  repository.git(['switch', '--quiet', 'topic']);
  repository.write('extra.txt', 'extra\n');
  repository.commit('Extra file');
  repository.git(['switch', '--quiet', 'main']);
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);

  await commitRow(page, 'Extra file').click({ button: 'right' });
  await page.getByRole('menuitem', { name: /^Copia su main/ }).click();
  await expect(page.getByText('Commit copiato')).toBeVisible();
  await expect(commitRow(page, 'Extra file')).toHaveCount(2);
  expect(repository.read(['log', '-1', '--format=%s'])).toBe('Extra file');

  await commitRow(page, 'First commit').click({ button: 'right' });
  await page.getByRole('menuitem', { name: /scarta tutto…/ }).click();
  await page.getByRole('button', { name: 'Scarta tutto' }).click();
  await expect(page.getByText(/^Il branch è tornato a/)).toBeVisible();
  expect(repository.read(['log', '-1', '--format=%s'])).toBe('First commit');
  await page.getByRole('status').getByRole('button', { name: 'Annulla' }).click();
  await expect(commitRow(page, 'Extra file')).toHaveCount(2);
  expect(repository.read(['log', '-1', '--format=%s'])).toBe('Extra file');
  expect(errors).toEqual([]);
});
