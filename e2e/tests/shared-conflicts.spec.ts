import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { collectErrors, commitRow, detailsOf, openRepository } from '../support/interface.ts';
import { TestRepository } from '../support/repository.ts';
import { expect, test } from '../support/shell.ts';
import { removeFolder } from '../support/temporary.ts';

/** Righe lontane fra loro, così ogni modifica resta per conto suo. */
function plan(changed: Readonly<Record<number, string>> = {}): string {
  const all = Array.from({ length: 24 }, (_, index) => changed[index + 1] ?? `line ${index + 1}`);
  return `${all.join('\n')}\n`;
}

let repository: TestRepository;
test.beforeEach(() => {
  repository = new TestRepository('conflitti');
  // I fine riga devono restare quelli scritti dalle prove.
  repository.git(['config', 'core.autocrlf', 'false']);
});
test.afterEach(() => repository.remove());

const editorOf = (page: Page): Locator =>
  page.getByRole('region', { name: 'Editor dei conflitti' });
const save = (page: Page) =>
  editorOf(page).getByRole('button', { name: 'Salva e segna come risolto' });
/** Apre un file dall'elenco dei conflitti: lo stesso nome può esserci anche fra i file di un commit. */
async function openConflict(page: Page, name: string): Promise<void> {
  const list = detailsOf(page).getByRole('region', { name: /^In conflitto/ });
  await list.getByTitle(new RegExp(`: ${name}$`)).click();
}

/** Risultato di uno scontro, in cui si può scrivere. */
const result = (page: Page, clash: number) =>
  editorOf(page).getByLabel(`Risultato dello scontro ${clash}`);
/** Casella di una parte: due per ogni scontro. */
const box = (page: Page, index: number) =>
  editorOf(page)
    .getByRole('checkbox', { name: /queste righe$/ })
    .nth(index);
const take = (page: Page, side: string) =>
  editorOf(page).getByRole('button', { name: `Prendi tutto da ${side}` });

/** Un branch e `main` che cambiano le stesse righe. */
function diverge(topic: Readonly<Record<number, string>>, main: Readonly<Record<number, string>>) {
  repository.write('plan.txt', plan());
  repository.commit('First plan');
  repository.git(['switch', '--quiet', '--create', 'topic']);
  repository.write('plan.txt', plan(topic));
  repository.commit('Topic work');
  repository.git(['switch', '--quiet', 'main']);
  repository.write('plan.txt', plan(main));
  repository.commit('Main work');
}

async function mergeTopic(page: Page): Promise<void> {
  const references = page.getByRole('navigation', { name: 'Riferimenti' });
  await references.getByTitle('topic').click({ button: 'right' });
  await page.getByRole('menuitem', { name: /^Unisci topic in main/ }).click();
  await expect(page.getByText('Unione in pausa.').first()).toBeVisible();
}

test('resolves a merge line by line, one file after the other', async ({ openInterface }) => {
  const latin = (text: string) => Buffer.from(text, 'latin1');
  const notes = join(repository.path, 'notes.txt');
  // Finisce senza andare a capo, e va a capo come in Windows.
  const write = (line: string) => writeFileSync(notes, latin(`Perché così?\r\n${line}\r\nFine`));
  write('Già scritto');
  repository.write('old.txt', 'old\n');
  repository.write('plan.txt', plan());
  repository.commit('First plan');
  repository.git(['switch', '--quiet', '--create', 'topic']);
  write('Più acqua');
  repository.write('plan.txt', plan({ 3: 'TOPIC 3', 12: 'TOPIC 12', 20: 'TOPIC 20' }));
  repository.git(['rm', '--quiet', 'old.txt']);
  repository.commit('Topic work');
  repository.git(['switch', '--quiet', 'main']);
  write('Meno acqua');
  repository.write('plan.txt', plan({ 3: 'MAIN 3', 12: 'MAIN 12', 24: 'MAIN 24' }));
  repository.write('old.txt', 'changed\n');
  repository.commit('Main work');

  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  await mergeTopic(page);

  // Dopo ogni file si passa al successivo, senza tornare all'elenco.
  await openConflict(page, 'notes.txt');
  const editor = editorOf(page);
  await editor.getByRole('checkbox', { name: 'Prendi queste righe' }).first().check();
  await result(page, 1).press('Control+End');
  await page.keyboard.type(', è già');
  await result(page, 1).press('Enter');
  await page.keyboard.type('troppa → qui');
  await expect(editor.getByRole('status')).toContainText('non esiste →');
  await expect(save(page)).toBeDisabled();
  for (let character = 0; character < 6; character += 1) {
    await page.keyboard.press('Backspace');
  }
  await page.keyboard.press('Control+Enter');

  await expect(editor).toContainText('topic ha eliminato questo file, main lo ha cambiato.');
  await editor.getByRole('button', { name: 'Tieni il file con le modifiche' }).click();

  await expect(editor).toContainText('Scontro 1 di 2');
  await box(page, 1).check();
  await box(page, 0).check();
  await page.keyboard.press('Alt+ArrowDown');
  await expect(editor).toContainText('Scontro 2 di 2');
  await editor.getByRole('button', { name: /MAIN 12$/ }).click();
  await expect(editor.getByRole('status')).toHaveText('Ogni scontro è deciso.');
  await save(page).click();

  await expect(editor).toHaveCount(0);
  await page.getByRole('button', { name: 'Completa l’unione' }).click();
  await expect(commitRow(page, /Merge branch 'topic'/)).toBeVisible();
  expect(repository.read(['show', 'HEAD:plan.txt'])).toBe(
    plan({ 3: 'TOPIC 3\nMAIN 3', 12: 'MAIN 12', 20: 'TOPIC 20', 24: 'MAIN 24' }).trim(),
  );
  // Righe, codifica e fine del file: come prima, byte per byte.
  expect(readFileSync(notes)).toEqual(latin('Perché così?\r\nMeno acqua, è già\r\ntroppa\r\nFine'));
  expect(repository.read(['show', 'HEAD:old.txt'])).toBe('changed');
  expect(repository.read(['status', '--porcelain'])).toBe('');
  expect(errors).toEqual([]);
});

test('keeps the draft, and gives back what was written by hand', async ({ openInterface }) => {
  diverge({ 3: 'TOPIC' }, { 3: 'MAIN' });
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  await mergeTopic(page);
  await openConflict(page, 'plan.txt');
  await take(page, 'topic').click();
  await page.keyboard.press('Escape');
  await expect(editorOf(page)).toHaveCount(0);

  // Intanto l'utente risolve lo stesso file nel suo editor, e non lo dice a nessuno.
  repository.write('plan.txt', plan({ 3: 'BY HAND' }));
  await openConflict(page, 'plan.txt');
  await expect(editorOf(page)).toContainText('c’è già qualcosa scritto a mano');
  await expect(result(page, 1)).toHaveValue('TOPIC');
  await save(page).click();
  await expect(detailsOf(page)).toContainText('risolto a mano');
  expect(repository.text('plan.txt')).toBe(plan({ 3: 'TOPIC' }));

  await page.getByRole('button', { name: 'Annulla' }).first().click();
  await expect(detailsOf(page)).toContainText('cambiato da entrambi');
  expect(repository.text('plan.txt')).toBe(plan({ 3: 'BY HAND' }));
  expect(errors).toEqual([]);
});

test('resolves the conflicts of a rebase and of a stash', async ({ openInterface }) => {
  diverge({ 3: 'TOPIC' }, { 3: 'MAIN' });
  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  const references = page.getByRole('navigation', { name: 'Riferimenti' });
  const branch = (name: string) =>
    references.locator('.reference').filter({ has: page.getByTitle(name, { exact: true }) });

  await branch('main').dragTo(branch('topic'));
  await page.getByRole('menuitem', { name: /^Fai partire main da topic/ }).click();
  await openConflict(page, 'plan.txt');
  await expect(editorOf(page)).toContainText('da dove riparti');
  await take(page, 'topic').click();
  await take(page, 'main').click();
  await save(page).click();
  await page.getByRole('button', { name: 'Continua il rebase' }).click();
  await expect(page.getByText('Rebase in pausa')).toHaveCount(0);
  await expect.poll(() => repository.read(['show', 'HEAD:plan.txt'])).toContain('MAIN');
  expect(repository.read(['log', '--format=%s'])).toBe('Main work\nTopic work\nFirst plan');

  repository.write('plan.txt', plan({ 3: 'SET ASIDE' }));
  repository.git(['stash', 'push', '--quiet']);
  repository.write('plan.txt', plan({ 3: 'NEWER' }));
  repository.commit('Newer work');
  await references.getByTitle(/WIP on main/).click({ button: 'right' });
  await page
    .getByRole('menuitem', { name: /^Riprendi/ })
    .first()
    .click();
  await openConflict(page, 'plan.txt');
  await expect(editorOf(page)).toContainText('le modifiche che riprendi');
  await take(page, 'main').click();
  await box(page, 1).check();
  await save(page).click();
  await expect(editorOf(page)).toHaveCount(0);
  expect(repository.text('plan.txt')).toBe(plan({ 3: 'NEWER\nSET ASIDE' }));
  expect(errors).toEqual([]);
});

test('finds its way in a file of thousands of lines', async ({ openInterface }) => {
  // Le righe lontane non si disegnano: arrivando a uno scontro devono esserci.
  const ends = { BASE: 'z', TOPIC: 'y', MAIN: 'x' };
  const long = (who: keyof typeof ends) => {
    const mine = [2, 1500, 1501, 2999];
    const all = Array.from({ length: 3000 }, (_, index) => {
      const line = `line ${index + 1} ${'·'.repeat(index % 60)}`;
      return mine.includes(index + 1) ? `${who} ${index + 1}` : line;
    });
    return `${all.join('\n')}\n${ends[who].repeat(9000)}\n`;
  };
  repository.write('long.txt', long('BASE'));
  repository.commit('First');
  repository.git(['switch', '--quiet', '--create', 'topic']);
  repository.write('long.txt', long('TOPIC'));
  repository.commit('Topic work');
  repository.git(['switch', '--quiet', 'main']);
  repository.write('long.txt', long('MAIN'));
  repository.commit('Main work');

  const page = await openInterface(repository);
  const errors = collectErrors(page);
  await openRepository(page, repository.path);
  await mergeTopic(page);
  await openConflict(page, 'long.txt');
  const editor = editorOf(page);
  await expect(editor).toContainText('Scontro 1 di 4');
  await box(page, 0).check();
  await page.keyboard.press('Alt+ArrowDown');
  await editor.getByRole('button', { name: /TOPIC 1501$/ }).click();
  await editor.getByRole('button', { name: /MAIN 1500$/ }).click();
  await expect(result(page, 2)).toHaveValue('TOPIC 1501\nMAIN 1500');
  await page.keyboard.press('Alt+ArrowDown');
  await expect(editor.getByRole('button', { name: /MAIN 2999$/ })).toBeVisible();
  await result(page, 3).fill('MINE');
  // L'ultima riga è lunghissima: si vede accorciata, ma si prende intera.
  await box(page, 7).check();
  await save(page).click();
  await expect(editor).toHaveCount(0);
  const expected = long('MAIN')
    .replace('MAIN 1500\nMAIN 1501', 'TOPIC 1501\nMAIN 1500')
    .replace('MAIN 2999', 'MINE')
    .replace(ends.MAIN.repeat(9000), ends.TOPIC.repeat(9000));
  expect(repository.text('long.txt')).toBe(expected);
  expect(errors).toEqual([]);
});

test('joins local changes and received ones after a pull', async ({ openInterface }) => {
  const folder = mkdtempSync(join(tmpdir(), 'talea-team-'));
  const remote = join(folder, 'team.git');
  const theirs = new TestRepository('collega');
  try {
    repository.git(['init', '--quiet', '--bare', '--initial-branch=main', remote]);
    repository.write('plan.txt', plan());
    repository.commit('First plan');
    repository.git(['remote', 'add', 'origin', remote]);
    repository.git(['push', '--quiet', '--set-upstream', 'origin', 'main']);
    theirs.cloneFrom(remote);
    theirs.write('plan.txt', plan({ 3: 'THEIRS', 20: 'THEIRS TOO' }));
    theirs.commit('Their work');
    theirs.git(['push', '--quiet', 'origin', 'main']);
    repository.write('plan.txt', plan({ 3: 'MINE', 10: 'ONLY MINE' }));

    const page = await openInterface(repository, folder);
    const errors = collectErrors(page);
    await openRepository(page, repository.path);
    await page.getByRole('button', { name: /^Pull/ }).click();
    const question = page.getByRole('dialog', { name: 'Ti fidi di questo repository?' });
    await question.getByRole('button', { name: 'Mi fido, procedi' }).click();
    await expect(page.getByText('Pull riuscito.').first()).toBeVisible();
    await openConflict(page, 'plan.txt');
    await expect(editorOf(page)).toContainText('non ancora in un commit');
    await take(page, 'quelle arrivate').click();
    await box(page, 1).check();
    await save(page).click();
    await page.getByRole('button', { name: 'Fatto' }).click();
    await expect(page.getByText('Pull riuscito.')).toHaveCount(0);
    expect(repository.text('plan.txt')).toBe(
      plan({ 3: 'THEIRS\nMINE', 10: 'ONLY MINE', 20: 'THEIRS TOO' }),
    );
    expect(repository.read(['status', '--porcelain'])).toBe('M plan.txt');
    expect(repository.read(['stash', 'list'])).toBe('');
    expect(errors).toEqual([]);
  } finally {
    await theirs.remove();
    await removeFolder(folder);
  }
});

test('a click where the lines begin to disappear takes the line clicked', async ({
  openInterface,
}) => {
  const lines = (who: string) =>
    Object.fromEntries([3, 9, 15, 21].map((line) => [line, `${who} ${line}`]));
  diverge(lines('TOPIC'), lines('MAIN'));
  const page = await openInterface(repository);
  await openRepository(page, repository.path);
  await mergeTopic(page);
  await openConflict(page, 'plan.txt');
  const pane = editorOf(page).locator('[data-pane="versions"]');
  const line = pane.getByRole('button', { name: /TOPIC 21$/ });
  // Della riga si vede appena il bordo di sopra, in fondo al riquadro.
  await line.evaluate((element) => {
    const viewport = element.closest<HTMLElement>('[data-pane]');
    const below =
      element.getBoundingClientRect().top - (viewport?.getBoundingClientRect().bottom ?? 0);
    viewport?.scrollBy(0, below + 8);
  });
  const { x, y } = (await line.boundingBox()) ?? { x: 0, y: 0 };
  await page.mouse.move(x + 90, y + 4);
  await page.mouse.down();
  await page.waitForTimeout(150);
  await page.mouse.up();
  await expect(line).toHaveAttribute('aria-pressed', 'true');
  await expect(result(page, 4)).toHaveValue('TOPIC 21');
});

test('a file converted by one side keeps one kind of line ending', async ({ openInterface }) => {
  const plan = join(repository.path, 'plan.txt');
  const write = (lines: readonly string[], ending: string) =>
    writeFileSync(plan, lines.map((line) => line + ending).join(''));
  write(['first', 'second', 'third'], '\r\n');
  repository.commit('First plan');
  repository.git(['switch', '--quiet', '--create', 'topic']);
  write(['first', 'second', 'third'], '\n');
  repository.commit('Convert');
  repository.git(['switch', '--quiet', 'main']);
  write(['first', 'changed', 'third'], '\r\n');
  repository.commit('Main work');
  const page = await openInterface(repository);
  await openRepository(page, repository.path);
  await mergeTopic(page);
  await openConflict(page, 'plan.txt');
  await expect(editorOf(page).getByText('a capo CRLF')).toBeVisible();
  await expect(editorOf(page).getByText('a capo LF')).toBeVisible();
  await take(page, 'topic').click();
  // Una riga nuova va a capo come le vicine, e non come di solito nel nostro file.
  await result(page, 1).press('Control+End');
  await result(page, 1).pressSequentially('\nfourth');
  await editorOf(page)
    .getByRole('button', { name: /changed$/ })
    .click();
  await expect(editorOf(page).getByText('Il risultato va a capo in due modi.')).toBeVisible();
  await editorOf(page).getByRole('button', { name: 'Tutto LF' }).click();
  await save(page).click();
  await expect(editorOf(page)).toBeHidden();
  expect(readFileSync(plan, 'utf8')).toBe('first\nsecond\nthird\nfourth\nchanged\n');
});
