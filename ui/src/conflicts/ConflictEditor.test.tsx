import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { ConflictContent, WorkTreeStatus } from '../generated/api';
import { startEngine, type TestEngine } from '../test-engine';
import { cleanStatus, commitId } from '../test-samples';
import { openRepository } from '../test-screen';

type TextContent = Extract<ConflictContent, { kind: 'text' }>;
type WholeContent = Extract<ConflictContent, { kind: 'whole' }>;

const status: WorkTreeStatus = {
  ...cleanStatus,
  paused: { kind: 'merge', from: 'topic', commit: commitId('c') },
  conflicted: [
    { path: 'src/a.ts', conflict: 'both_modified' },
    { path: 'src/b.ts', conflict: 'deleted_by_them' },
  ],
};

const content: TextContent = {
  kind: 'text',
  parts: [
    { kind: 'same', lines: ['first\n'] },
    { kind: 'clash', ours: ['mine 1\n', 'mine 2\n'], theirs: ['yours\n'], base: ['before\n'] },
    { kind: 'joined', from: 'theirs', lines: ['joined\n'], other: ['old\n'] },
    { kind: 'clash', ours: [], theirs: ['added\n'], base: ['gone\n'] },
    { kind: 'same', lines: ['last\n'] },
  ],
  encoding: 'utf-8',
  lineEnding: 'lf',
  isWrittenByHand: false,
  version: 'v1',
  source: 's1',
};

const removed: WholeContent = {
  kind: 'whole',
  reason: 'removed',
  conflict: 'deleted_by_them',
  isWrittenByHand: false,
};

let engine: TestEngine;
beforeEach(() => {
  engine = startEngine();
  engine.answer('repo.status', () => status);
  engine.answer('conflict.read', ({ path }) => (path === 'src/a.ts' ? content : removed));
});

const start = () => openRepository(engine);

/** Apre un file dall'elenco dei conflitti. */
async function openFile(user: UserEvent, name = 'src/a.ts') {
  const list = within(await screen.findByRole('complementary', { name: 'Dettaglio' }));
  await user.click(await list.findByTitle(new RegExp(`: ${name}$`)));
  await screen.findByRole('region', { name: 'Editor dei conflitti' });
}

async function open() {
  const user = await start();
  await openFile(user);
  return user;
}

const sent = (name: string) => engine.calls.findLast((call) => call.name === name)?.input;
const editor = () => within(screen.getByRole('region', { name: 'Editor dei conflitti' }));
const save = () => editor().getByRole('button', { name: 'Salva e segna come risolto' });
/** Casella di una parte: due per ogni scontro. */
const box = (index: number) => {
  const boxes = editor().getAllByRole<HTMLInputElement>('checkbox', { name: /queste righe$/ });
  return boxes[index] as HTMLInputElement;
};
/** Riga di una delle due versioni, dove si scontrano. */
const line = (text: string) => editor().getByRole('button', { name: new RegExp(`${text}$`) });
const result = (name: string) => editor().getByLabelText<HTMLTextAreaElement>(name);

describe('Conflict editor', () => {
  it('composes a file from both sides, and goes on to the next one', async () => {
    const user = await open();
    await editor().findByText('Restano 2 scontri da decidere.');
    expect(save().hasAttribute('disabled')).toBe(true);
    expect(editor().getByText('il tuo branch')).toBeDefined();
    expect(editor().getByText('quello che unisci')).toBeDefined();
    // Chi usa la tastiera comincia subito a scegliere.
    expect(document.activeElement).toBe(box(0));

    await user.click(box(1));
    await user.click(box(0));
    expect(result('Risultato dello scontro 1').value).toBe('yours\nmine 1\nmine 2');
    // Di quelle prese se ne può lasciare anche una sola.
    await user.click(line('yours'));
    await user.click(editor().getByRole('checkbox', { name: 'Togli queste righe' }));
    expect(editor().getByText('Ogni scontro è deciso.')).toBeDefined();

    engine.answer('repo.status', () => ({
      ...status,
      conflicted: status.conflicted.slice(1),
      resolved: [{ path: 'src/a.ts', resolution: 'edited' }],
    }));
    await user.click(save());
    expect(sent('conflict.write')).toMatchObject({
      path: 'src/a.ts',
      text: 'first\nmine 1\nmine 2\njoined\nlast\n',
      version: 'v1',
    });
    // Il file successivo lo ha eliminato una parte.
    await editor().findByText('topic ha eliminato questo file, main lo ha cambiato.');
    engine.answer('repo.status', () => ({ ...status, conflicted: [] }));
    await user.click(editor().getByRole('button', { name: 'Eliminalo' }));
    expect(sent('conflict.choose')).toMatchObject({ path: 'src/b.ts', side: 'theirs' });
    await waitFor(() =>
      expect(screen.queryByRole('region', { name: 'Editor dei conflitti' })).toBeNull(),
    );
  });

  it('takes a whole side at once, and starts over', async () => {
    const user = await open();
    await user.click(await editor().findByRole('button', { name: 'Prendi tutto da topic' }));
    expect(result('Risultato dello scontro 1').value).toBe('yours');
    expect(result('Risultato dello scontro 2').value).toBe('added');
    await user.click(editor().getByRole('button', { name: 'Ricomincia' }));
    expect(editor().getByText('Restano 2 scontri da decidere.')).toBeDefined();
    // Anche ricominciare si può annullare.
    await user.keyboard('{Control>}z{/Control}');
    expect(result('Risultato dello scontro 2').value).toBe('added');
  });

  it('can keep neither side of a clash', async () => {
    const user = await open();
    await user.click(await editor().findByRole('checkbox', { name: 'Nessuna delle due' }));
    const first = result('Risultato dello scontro 1');
    expect(first.placeholder).toBe('Nessuna riga: qui si tolgono');
    expect(editor().getByText('Resta uno scontro da decidere.')).toBeDefined();
    await user.click(box(1));
    expect(first.value).toBe('yours');
  });

  it('is used from the keyboard alone', async () => {
    const user = await open();
    await editor().findByText('Scontro 1 di 2');
    await user.keyboard('{ArrowDown}{ArrowDown}');
    expect(document.activeElement?.textContent).toContain('mine 2');
    await user.keyboard('{Enter}');
    expect(result('Risultato dello scontro 1').value).toBe('mine 2');
    await user.keyboard('{ArrowRight}');
    expect(document.activeElement?.textContent).toContain('yours');
    await user.keyboard('{Alt>}{ArrowDown}{/Alt}');
    expect(editor().getByText('Scontro 2 di 2')).toBeDefined();
    expect(document.activeElement).toBe(box(2));
    await user.keyboard('{ArrowRight} ');
    expect(result('Risultato dello scontro 2').value).toBe('added');
    await user.keyboard('{Control>}{Enter}{/Control}');
    expect(sent('conflict.write')).toMatchObject({
      text: 'first\nmine 2\njoined\nadded\nlast\n',
    });
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('region', { name: 'Editor dei conflitti' })).toBeNull();
  });

  it('lets the user write, undo and find the draft again', async () => {
    const user = await open();
    const first = await waitFor(() => result('Risultato dello scontro 1'));
    await user.type(first, 'my own{Enter}text');
    expect(first.value).toBe('my own\ntext');
    expect(editor().getByText('Resta uno scontro da decidere.')).toBeDefined();
    await user.keyboard('{Control>}z{/Control}');
    expect(first.value).toBe('my own');
    expect(engine.calls.some(({ name }) => name === 'undo.last')).toBe(false);
    await user.keyboard('{Control>}{Shift>}z{/Shift}{/Control}');
    expect(first.value).toBe('my own\ntext');
    // Da un pezzo all'altro, come in un testo solo.
    first.setSelectionRange(first.value.length, first.value.length);
    await user.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(result('Risultato dalla riga 4'));

    await user.keyboard('{Escape}');
    const list = within(screen.getByRole('complementary', { name: 'Dettaglio' }));
    await user.click(list.getByTitle(/: src\/a\.ts$/));
    await waitFor(() => expect(result('Risultato dello scontro 1').value).toBe('my own\ntext'));
    // Si ricomincia da ciò che manca.
    expect(editor().getByText('Scontro 2 di 2')).toBeDefined();
  });

  it('can leave one empty line, or none', async () => {
    const user = await open();
    const first = await waitFor(() => result('Risultato dello scontro 1'));
    await user.type(first, '{Enter}');
    await user.click(box(2));
    const composed = async () => {
      await user.click(save());
      return (sent('conflict.write') as { text: string }).text;
    };
    expect(await composed()).toBe('first\n\njoined\nlast\n');
    await user.type(first, '{Backspace}');
    expect(first.placeholder).toBe('Nessuna riga: qui si tolgono');
    expect(await composed()).toBe('first\njoined\nlast\n');
  });

  it('says what saving would replace', async () => {
    engine.answer('conflict.read', () => ({ ...content, isWrittenByHand: true }));
    const user = await open();
    await editor().findByText(/c’è già qualcosa scritto a mano/);
    await user.click(editor().getByRole('button', { name: 'Guarda il file com’è' }));
    await screen.findByRole('region', { name: 'Differenze' });
  });

  it('points out what the encoding of the file cannot hold', async () => {
    engine.answer('conflict.read', () => ({ ...content, encoding: 'windows-1252' }));
    const user = await open();
    await user.click(await editor().findByRole('button', { name: 'Prendi tutto da topic' }));
    const last = result('Risultato dalla riga 5');
    fireEvent.change(last, { target: { value: 'last → 漢' } });
    expect(editor().getByRole('status').textContent).toMatch(/non esiste → 漢/);
    expect(save().hasAttribute('disabled')).toBe(true);
    fireEvent.change(last, { target: { value: 'last €' } });
    expect(save().hasAttribute('disabled')).toBe(false);
  });

  it('keeps what was chosen when the file has changed meanwhile', async () => {
    const user = await open();
    await user.click(await editor().findByRole('button', { name: 'Prendi tutto da topic' }));
    engine.refuse('conflict.write', 'files_changed');
    engine.answer('conflict.read', () => ({ ...content, isWrittenByHand: true, version: 'v2' }));
    await user.click(save());
    await editor().findByText(/c’è già qualcosa scritto a mano/);
    expect(result('Risultato dello scontro 1').value).toBe('yours');
    engine.answer('conflict.write', () => null);
    await user.click(save());
    expect(sent('conflict.write')).toMatchObject({ version: 'v2' });
  });

  it('does not leave behind what is typed while saving', async () => {
    const user = await open();
    await user.click(await editor().findByRole('button', { name: 'Prendi tutto da topic' }));
    let end = () => {};
    engine.answer('conflict.write', () => {
      return new Promise((done) => {
        end = () => done(null);
      });
    });
    await user.click(save());
    expect(editor().getByRole('button', { name: 'Salvo…' }).hasAttribute('disabled')).toBe(true);
    fireEvent.change(result('Risultato dello scontro 2'), { target: { value: 'added later' } });
    engine.answer('repo.status', () => ({
      ...status,
      conflicted: status.conflicted.slice(1),
      resolved: [{ path: 'src/a.ts', resolution: 'edited' }],
    }));
    end();
    await editor().findByText(/^Già risolto con un testo tuo\./);
    expect(result('Risultato dello scontro 2').value).toBe('added later');
    engine.answer('conflict.write', () => null);
    await user.click(save());
    expect(sent('conflict.write')).toMatchObject({
      text: 'first\nyours\njoined\nadded later\nlast\n',
    });
    await editor().findByText('topic ha eliminato questo file, main lo ha cambiato.');
  });

  it('stays open when the operation that stopped there ends a moment later', async () => {
    // Con una modifica locale si guardano già le modifiche, e non l'ultimo commit.
    const unstaged = [{ path: 'notes.txt', change: { kind: 'modified' } }] as const;
    engine.answer('repo.status', () => ({ ...cleanStatus, unstaged }));
    let end = () => {};
    engine.answer('merge.start', () => {
      // Il conflitto si vede appena git lo scrive.
      engine.answer('repo.status', () => status);
      engine.announce({ references: false, files: true });
      return new Promise((done) => {
        end = () => done({ kind: 'conflicts' });
      });
    });
    const user = await start();
    fireEvent.contextMenu(screen.getByTitle('feature/one'));
    await user.click(await screen.findByRole('menuitem', { name: /^Unisci feature\/one in main/ }));
    await openFile(user);
    await editor().findByText('Scontro 1 di 2');
    end();
    await waitFor(() => expect(screen.queryByText(/Unione di feature\/one/)).toBeNull());
    expect(editor().getByText('Scontro 1 di 2')).toBeDefined();
  });

  it('asks for a whole version where lines cannot be joined', async () => {
    engine.answer('conflict.read', () => ({
      ...removed,
      reason: 'binary',
      conflict: 'both_modified',
      isWrittenByHand: true,
    }));
    const user = await open();
    await editor().findByText(/Non è un file di testo/);
    editor().getByText(/c’è già qualcosa scritto a mano/);
    await user.click(editor().getByRole('button', { name: 'Tieni la versione di topic' }));
    expect(sent('conflict.choose')).toMatchObject({ path: 'src/a.ts', side: 'theirs' });
  });

  it('says which choice deletes the file, also when it was already resolved', async () => {
    engine.answer('repo.status', () => ({
      ...status,
      resolved: [{ path: 'src/c.ts', resolution: 'ours' }],
    }));
    const user = await start();
    await openFile(user, 'src/c.ts');
    await editor().findByText(/^Già risolto/);
    expect(editor().getByRole('button', { name: 'Eliminalo' })).toBeDefined();
    await user.click(editor().getByRole('button', { name: 'Tieni il file con le modifiche' }));
    expect(sent('conflict.choose')).toMatchObject({ path: 'src/c.ts', side: 'ours' });
  });
});
