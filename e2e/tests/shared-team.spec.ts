import { mkdtempSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { collectErrors, commitRow, detailsOf, openRepository } from '../support/interface.ts';
import { TestRepository } from '../support/repository.ts';
import { expect, test } from '../support/shell.ts';
import { removeFolder } from '../support/temporary.ts';

/** Venti righe, alcune cambiate: abbastanza lontane, due modifiche si uniscono da sole. */
function lines(changed: Readonly<Record<number, string>> = {}): string {
  const all = Array.from({ length: 20 }, (_, index) => changed[index + 1] ?? `line ${index + 1}`);
  return `${all.join('\n')}\n`;
}

let folder: string;
let mine: TestRepository;
let theirs: TestRepository;
test.beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), 'talea-team-'));
  const remote = join(folder, 'team.git');
  mine = new TestRepository('mio');
  mine.git(['init', '--quiet', '--bare', '--initial-branch=main', remote]);
  mine.write('shared.txt', lines());
  mine.write('other.txt', 'first\n');
  mine.commit('First commit');
  mine.git(['remote', 'add', 'origin', remote]);
  mine.git(['push', '--quiet', '--set-upstream', 'origin', 'main']);
  theirs = new TestRepository('collega');
  theirs.cloneFrom(remote);
});
test.afterEach(async () => {
  await mine.remove();
  await theirs.remove();
  await removeFolder(folder);
});

/** Per ciò che avvia molti comandi uno dopo l'altro. */
const LONG = { timeout: 40_000 };

const button = (page: Page, name: 'Pull' | 'Push') =>
  page.getByRole('button', { name: new RegExp(`^${name}`) });
const branch = (repository: TestRepository, name: string) => repository.read(['rev-parse', name]);

/** Il remoto è una cartella, e git ne avvierebbe gli hook: prima della prima modifica l'utente lo vede. */
async function trust(page: Page): Promise<void> {
  const question = page.getByRole('dialog', { name: 'Ti fidi di questo repository?' });
  await expect(question).toContainText('remote.origin.url');
  await question.getByRole('button', { name: 'Mi fido, procedi' }).click();
}

/** Registra tutto ciò che è cambiato. */
async function commit(page: Page, message: string, isFirst = false): Promise<void> {
  const details = detailsOf(page);
  await details.getByLabel('Titolo del commit').fill(message);
  await details.getByRole('button', { name: /^Commit/ }).click();
  if (isFirst) {
    await trust(page);
  }
  await expect(commitRow(page, message)).toBeVisible();
}

test('two people work on the same branch, with uncommitted changes', async ({
  openInterface,
  openForColleague,
}) => {
  test.slow();
  mine.write('other.txt', 'mine\n');
  theirs.write('shared.txt', lines({ 2: 'THEIRS' }));
  const [me, colleague] = await Promise.all([
    openInterface(mine, folder),
    openForColleague(theirs, folder),
  ]);
  const errors = [collectErrors(me), collectErrors(colleague)];
  await Promise.all([openRepository(me, mine.path), openRepository(colleague, theirs.path)]);

  await commit(colleague, 'Their work', true);
  await button(colleague, 'Push').click();
  await expect(colleague.getByText('Un commit inviato a origin/main')).toBeVisible();

  // Ho un commit, una modifica nello stesso file e un file nuovo: il mio invio arriva secondo.
  await commit(me, 'My work', true);
  mine.write('shared.txt', lines({ 18: 'MINE' }));
  mine.write('new.txt', 'MINE\n');
  await expect(detailsOf(me)).toContainText('new.txt');
  await button(me, 'Push').click();
  const question = me.getByRole('dialog', { name: 'Nel remoto c’è un commit che non hai' });
  await expect(question).toContainText('Their work');
  await question.getByRole('button', { name: 'Pull, poi Push' }).click();
  // Riceve, unisce, rimette le modifiche e invia.
  await expect(me.getByText('2 commit inviati a origin/main')).toBeVisible(LONG);
  expect(mine.text('shared.txt')).toBe(lines({ 2: 'THEIRS', 18: 'MINE' }));
  expect(mine.read(['status', '--porcelain'])).toBe('M shared.txt\n?? new.txt');
  expect(mine.read(['stash', 'list'])).toBe('');

  await button(colleague, 'Pull').click();
  await expect(colleague.getByText('2 commit ricevuti da origin/main')).toBeVisible();
  expect(theirs.text('other.txt')).toBe('mine\n');
  expect(branch(theirs, 'HEAD')).toBe(branch(mine, 'HEAD'));

  // Stavolta cambiamo la stessa riga, e la mia modifica non è in un commit.
  theirs.write('shared.txt', lines({ 2: 'THEIRS', 18: 'THEIRS TOO' }));
  await commit(colleague, 'The same line');
  await button(colleague, 'Push').click();
  await expect(colleague.getByText('Un commit inviato a origin/main')).toBeVisible();
  await button(me, 'Pull').click();
  await expect(me.getByText('Pull riuscito.').first()).toBeVisible();
  await expect(button(me, 'Push')).toBeDisabled();
  await me.getByTitle('Tieni le tue modifiche').click();
  await me.getByRole('button', { name: 'Fatto' }).click();
  await expect(button(me, 'Push')).toBeEnabled();
  expect(mine.text('shared.txt')).toBe(lines({ 2: 'THEIRS', 18: 'MINE' }));
  expect(mine.text('new.txt')).toBe('MINE\n');
  expect(branch(mine, 'HEAD')).toBe(branch(theirs, 'HEAD'));

  await me.getByRole('button', { name: 'Annulla' }).first().click();
  await expect(commitRow(me, 'The same line')).toBeVisible();
  await expect(me.getByText('Annullato: pull da origin/main')).toBeVisible();
  expect(mine.text('shared.txt')).toBe(lines({ 2: 'THEIRS', 18: 'MINE' }));
  expect(branch(mine, 'HEAD')).toBe(branch(theirs, 'HEAD~1'));
  expect(mine.read(['status', '--porcelain'])).toBe('M shared.txt\n?? new.txt');
  expect(errors).toEqual([[], []]);
});

test('publishes a branch, corrects it, and deletes it for everybody', async ({ openInterface }) => {
  mine.git(['switch', '--quiet', '--create', 'topic']);
  mine.write('topic.txt', 'first try\n');
  mine.commit('Topic work');
  mine.git(['tag', 'v1']);
  const page = await openInterface(mine, folder);
  const errors = collectErrors(page);
  await openRepository(page, mine.path);
  const references = page.getByRole('navigation', { name: 'Riferimenti' });

  await button(page, 'Push').click();
  const publishing = page.getByRole('dialog', { name: 'Pubblica topic' });
  await publishing.getByLabel(/^Nome nel remoto/).fill('feature/topic');
  await publishing.getByRole('button', { name: 'Pubblica' }).click();
  await trust(page);
  await expect(page.getByText('Pubblicato in origin/feature/topic')).toBeVisible();
  expect(branch(mine, 'origin/feature/topic')).toBe(branch(mine, 'topic'));

  // Correggo un commit già inviato: nel remoto c'è ancora quello di prima.
  mine.write('topic.txt', 'second try\n');
  mine.git(['commit', '--quiet', '--all', '--amend', '--message=Topic work, corrected']);
  await expect(commitRow(page, 'Topic work, corrected')).toBeVisible();
  await button(page, 'Push').click();
  const overwriting = page.getByRole('dialog', { name: 'Sovrascrivere origin/feature/topic?' });
  await expect(overwriting).toContainText('Hai riscritto dei commit già inviati');
  await expect(overwriting).toContainText('Topic work');
  await overwriting.getByRole('button', { name: 'Sovrascrivi il remoto' }).click();
  await expect(page.getByText('Pubblicato in origin/feature/topic')).toBeVisible();
  expect(branch(mine, 'origin/feature/topic')).toBe(branch(mine, 'topic'));

  await references.getByRole('button', { name: /^Tag/ }).click();
  await references.getByTitle('v1').click({ button: 'right' });
  await page.getByRole('menuitem', { name: /^Invia al remoto/ }).click();
  await expect(page.getByText('Tag v1 inviato a origin')).toBeVisible();

  mine.git(['switch', '--quiet', 'main']);
  mine.git(['branch', '--quiet', '--delete', '--force', 'topic']);
  await expect(page.getByTestId('head')).toHaveText('main');
  await references.getByTitle('origin/feature/topic').click({ button: 'right' });
  await page.getByRole('menuitem', { name: /^Elimina da origin/ }).click();
  const deleting = page.getByRole('dialog', { name: 'Eliminare feature/topic da origin?' });
  await expect(deleting).toContainText('Topic work, corrected');
  await deleting.getByRole('button', { name: 'Elimina dal remoto' }).click();
  await expect(page.getByText('feature/topic eliminato dal remoto')).toBeVisible();
  await expect(references.getByTitle('origin/feature/topic')).toHaveCount(0);
  expect(mine.read(['ls-remote', '--heads', 'origin'])).not.toContain('topic');
  expect(errors).toEqual([]);
});

test('clones the project of the team, and opens it', async ({ openInterface }) => {
  mine.write('shared.txt', lines({ 2: 'MINE' }));
  mine.commit('Second commit');
  mine.git(['push', '--quiet']);
  const page = await openInterface(theirs, folder);
  const errors = collectErrors(page);
  await page.getByRole('button', { name: 'Clona un repository…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Clona un repository' });
  await dialog.getByLabel('Indirizzo').fill(join(folder, 'team.git'));
  await dialog.getByLabel('Dentro la cartella').fill(theirs.parent);
  await expect(dialog.getByLabel('Con il nome')).toHaveValue('team');
  await dialog.getByRole('button', { name: 'Clona', exact: true }).click();

  await expect(commitRow(page, 'Second commit')).toBeVisible(LONG);
  await expect(page.getByTestId('head')).toHaveText('main');
  await expect(page.getByText('Nessuna modifica locale')).toBeVisible();
  const cloned = join(theirs.parent, 'team');
  expect(readFileSync(join(cloned, 'shared.txt'), 'utf8')).toBe(lines({ 2: 'MINE' }));

  // La stessa cartella ora è occupata, e nessuno la tocca.
  await page.getByTitle('Apri un altro repository').click();
  await page.getByRole('button', { name: 'Clona un repository…' }).click();
  await dialog.getByLabel('Indirizzo').fill(join(folder, 'team.git'));
  await expect(dialog.getByLabel('Dentro la cartella')).toHaveValue(theirs.parent);
  await dialog.getByRole('button', { name: 'Clona', exact: true }).click();
  await expect(dialog.getByRole('alert')).toBeVisible();
  await dialog.getByRole('button', { name: 'Non ora' }).click();
  await expect(dialog).toHaveCount(0);
  expect(errors).toEqual([]);
});
