import { collectErrors, commitRow, detailsOf, openRepository } from '../support/interface.ts';
import { TestRepository } from '../support/repository.ts';
import { expect, test } from '../support/shell.ts';

let repository: TestRepository;
test.beforeEach(() => {
  repository = new TestRepository('rami');
  const lines = (first: string, last: string) => `${first}\n2\n3\n4\n5\n6\n7\n${last}\n`;
  repository.write('shared.txt', lines('1', '8'));
  repository.commit('First commit');
  repository.git(['switch', '--quiet', '--create', 'topic']);
  repository.write('shared.txt', lines('topic', '8'));
  repository.commit('Topic work');
  repository.git(['switch', '--quiet', 'main']);
  repository.write('shared.txt', lines('1', 'mine'));
});
test.afterEach(() => repository.remove());

test('switches branch taking the local changes along, and goes back', async ({ openInterface }) => {
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  const references = page.getByRole('navigation', { name: 'Riferimenti' });

  await references.getByTitle('topic').click({ button: 'right' });
  await page.getByRole('menuitem', { name: /^Passa a topic/ }).click();
  const question = page.getByRole('dialog', { name: 'Le modifiche locali sono d’intralcio' });
  await expect(question).toContainText('shared.txt');
  await question.getByRole('button', { name: 'Mettile da parte e procedi' }).click();
  await expect(page.getByTestId('head')).toHaveText('topic');
  await expect(page.getByText('Ora sei su topic')).toBeVisible();
  expect(repository.read(['diff', '--unified=0', '--no-color']).split('\n').slice(-2)).toEqual([
    '-8',
    '+mine',
  ]);

  await page.getByRole('button', { name: 'Annulla' }).first().click();
  await expect(page.getByTestId('head')).toHaveText('main');
  expect(repository.read(['stash', 'list'])).toBe('');
  expect(repository.read(['show', ':shared.txt'])).toContain('1\n2');
  expect(errors).toEqual([]);
});

test('creates a branch, puts changes aside and takes them back', async ({ openInterface }) => {
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  const details = detailsOf(page);
  const references = page.getByRole('navigation', { name: 'Riferimenti' });

  await page.getByRole('button', { name: 'Stash', exact: true }).click();
  await expect(details).toContainText('Nessuna modifica');
  // Anche lo stash riporta il titolo del commit da cui parte.
  const start = commitRow(page, 'First commit').filter({ hasNotText: 'WIP on' });
  await start.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Crea un branch da qui…' }).click();
  await page.getByLabel('Nome').fill('nuovo ramo 🌱');
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('head')).toHaveText('nuovo-ramo-🌱');
  expect(repository.read(['branch', '--show-current'])).toBe('nuovo-ramo-🌱');

  await references.getByTitle(/^stash@\{0\}/).click({ button: 'right' });
  await page.getByRole('menuitem', { name: /^Riprendi le modifiche/ }).click();
  await expect(details).toContainText('shared.txt');
  expect(repository.read(['stash', 'list'])).toBe('');

  // `topic` contiene un commit che non è altrove: prima di eliminarlo lo si viene a sapere.
  await references.getByTitle('topic').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Elimina' }).click();
  const question = page.getByRole('dialog', { name: 'Eliminare topic?' });
  await expect(question).toContainText('un commit che non è in nessun altro branch');
  await question.getByRole('button', { name: 'Elimina il branch' }).click();
  await expect(references.getByTitle('topic')).toHaveCount(0);
  await page.getByRole('status').getByRole('button', { name: 'Annulla' }).click();
  await expect(references.getByTitle('topic')).toBeVisible();
  expect(errors).toEqual([]);
});
