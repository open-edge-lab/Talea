import {
  collectErrors,
  commitRow,
  detailsOf,
  historyOf,
  openRepository,
} from '../support/interface.ts';
import { repositoryWithHistory, type TestRepository } from '../support/repository.ts';
import { expect, test } from '../support/shell.ts';

let repository: TestRepository;
test.beforeEach(() => {
  repository = repositoryWithHistory();
});
test.afterEach(() => repository.remove());

test('walks through the history and the files of a commit', async ({ openInterface }) => {
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);

  // Si parte dal commit su cui si lavora.
  const merge = commitRow(page, /Merge/);
  await expect(merge).toHaveAttribute('aria-selected', 'true');
  await expect(detailsOf(page).getByRole('heading', { level: 1 })).toHaveText(
    'Merge the side work',
  );

  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await expect(detailsOf(page).getByRole('heading', { level: 1 })).toHaveText('Commit 300');
  await page.keyboard.press('Enter');
  const difference = page.getByRole('region', { name: 'Differenze' });
  await expect(difference.locator('[data-change=added]')).toContainText('line 300');
  await page.keyboard.press('Escape');
  await expect(difference).toBeHidden();

  // Le righe lontane arrivano mentre si scorre.
  await page.keyboard.press('End');
  await expect(commitRow(page, /Commit 1(?!\d)/)).toBeVisible();
  await expect(detailsOf(page)).toContainText('Nessuno, è il primo commit');
  await page.keyboard.press('Home');
  await expect(merge).toBeInViewport();
  expect(errors).toEqual([]);
});

test('colors the code without blocking the page', async ({ openInterface }) => {
  repository.write('Città.cs', 'public class Città { } // però\n');
  // Un file così occuperebbe l'analizzatore per una decina di secondi.
  repository.write('slow.yaml', '- '.repeat(20_000));
  repository.commit('Code');
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  const difference = page.getByRole('region', { name: 'Differenze' });

  await detailsOf(page).getByRole('button', { name: 'slow.yaml' }).click();
  await expect(difference.locator('[data-change=added]')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(difference).toBeHidden({ timeout: 1000 });

  await detailsOf(page).getByRole('button', { name: 'Città.cs' }).click();
  await expect(difference.locator('.code-keyword')).toHaveText(['public', 'class']);
  await expect(difference.locator('.code-comment')).toHaveText('// però');
  expect(errors).toEqual([]);
});

test('goes to a branch, sees it alone and hides it', async ({ openInterface }) => {
  const page = await openInterface(repository);
  await openRepository(page, repository.path);
  const references = page.getByRole('navigation', { name: 'Riferimenti' });
  const side = references.getByRole('button', { name: 'ramo-è-🌱' });

  await side.click();
  await expect(commitRow(page, /Side work/)).toHaveAttribute('aria-selected', 'true');

  // I comandi compaiono solo sul branch sotto il puntatore.
  await references.getByRole('button', { name: 'Mostra solo questo branch' }).click();
  await expect(commitRow(page, /Merge/)).toHaveCount(0);
  await expect(commitRow(page, /Side work/)).toBeVisible();
  await page.getByRole('button', { name: 'Solo feature/ramo-è-🌱' }).click();
  await expect(commitRow(page, /Merge/)).toBeVisible();
});

test('finds commits and shows only the results', async ({ openInterface }) => {
  const page = await openInterface(repository);
  await openRepository(page, repository.path);
  await expect(historyOf(page)).toBeFocused();

  await page.keyboard.press('/');
  await page.keyboard.type('commit 29');
  await expect(page.getByText('13 commit trovati')).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(commitRow(page, 'Commit 299')).toHaveAttribute('aria-selected', 'true');

  await page.getByRole('button', { name: 'Mostra solo questi' }).click();
  await expect(historyOf(page).getByRole('option')).toHaveCount(13);
  await page.getByRole('button', { name: 'Azzera ricerca' }).click();
  await expect(commitRow(page, 'Commit 300')).toBeVisible();
});

test('shows the history of a single file', async ({ openInterface }) => {
  const page = await openInterface(repository);
  await openRepository(page, repository.path);
  await commitRow(page, /Side work/).click();
  await detailsOf(page).getByRole('button', { name: 'side.txt' }).click();
  await page.getByRole('button', { name: 'Storia del file' }).click();

  await expect(page.getByText('1 commit trovato')).toBeVisible();
  await expect(historyOf(page).getByRole('option')).toHaveCount(1);
  await expect(commitRow(page, /Side work/)).toHaveAttribute('aria-selected', 'true');
});

test('keeps still what is on screen when new commits arrive', async ({ openInterface }) => {
  const page = await openInterface(repository);
  await openRepository(page, repository.path);
  await expect(commitRow(page, /Merge/)).toHaveAttribute('aria-selected', 'true');
  await historyOf(page).hover();
  await page.mouse.wheel(0, 3000);
  const middle = commitRow(page, /Commit 190(?!\d)/);
  await expect(middle).toBeInViewport();
  const before = await middle.boundingBox();

  repository.write('new.txt', 'new');
  repository.commit('From a terminal');
  await expect(page.getByText('303 commit')).toBeVisible();
  await expect.poll(async () => (await middle.boundingBox())?.y).toBe(before?.y);

  // La prima riga è quella delle modifiche locali.
  await historyOf(page).press('Home');
  await expect(commitRow(page, 'Nessuna modifica locale')).toHaveAttribute('aria-selected', 'true');
  await historyOf(page).press('ArrowDown');
  await expect(commitRow(page, 'From a terminal')).toHaveAttribute('aria-selected', 'true');
});
