import { fireEvent, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import {
  box,
  conflictStatus,
  countOf,
  editor,
  line,
  openConflict,
  openedFile,
  openFirstConflict,
  refresh,
  removedContent,
  result,
  resultOfClash,
  saveButton,
  savedStatus,
  sentTo,
  settle,
  shortContent,
  takeAll,
  textContent,
  whenComposing,
} from '../test-conflicts';
import { startEngine, type TestEngine } from '../test-engine';
import { cleanStatus } from '../test-samples';
import { detailsPanel, openRepository, switchRepository } from '../test-screen';

let engine: TestEngine;
beforeEach(() => {
  engine = startEngine();
  engine.answer('repo.status', () => conflictStatus);
  engine.answer('conflict.read', ({ path }) =>
    path === 'src/a.ts' ? textContent : removedContent,
  );
});

describe('What is written in a conflict', () => {
  it('lets the user write, undo and find the draft again', async () => {
    const user = await openFirstConflict(engine);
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
    await openConflict(user);
    await waitFor(() => expect(result('Risultato dello scontro 1').value).toBe('my own\ntext'));
    // Si ricomincia da ciò che manca.
    expect(editor().getByText('Scontro 2 di 2')).toBeDefined();
  });

  it('keeps what was chosen when the file has changed meanwhile', async () => {
    const user = await openFirstConflict(engine);
    await user.click(await editor().findByRole('button', { name: 'Prendi tutto da topic' }));
    engine.refuse('conflict.write', 'files_changed');
    engine.answer('conflict.read', () => ({
      ...textContent,
      isWrittenByHand: true,
      version: 'v2',
    }));
    await user.click(saveButton());
    await editor().findByText(/c’è già qualcosa scritto a mano/);
    expect(result('Risultato dello scontro 1').value).toBe('yours');
    engine.answer('conflict.write', () => null);
    await user.click(saveButton());
    expect(sentTo(engine, 'conflict.write')).toMatchObject({ version: 'v2' });
  });

  it('does not leave behind what is typed while saving', async () => {
    const user = await openFirstConflict(engine);
    await user.click(await editor().findByRole('button', { name: 'Prendi tutto da topic' }));
    let end = () => {};
    engine.answer('conflict.write', () => {
      return new Promise((done) => {
        end = () => done(null);
      });
    });
    await user.click(saveButton());
    expect(editor().getByRole('button', { name: 'Salvo…' }).hasAttribute('disabled')).toBe(true);
    fireEvent.change(result('Risultato dello scontro 2'), { target: { value: 'added later' } });
    engine.answer('repo.status', () => ({
      ...conflictStatus,
      conflicted: conflictStatus.conflicted.slice(1),
      resolved: [{ path: 'src/a.ts', resolution: 'edited' }],
    }));
    end();
    await editor().findByText(/^Già risolto con un testo tuo\./);
    await waitFor(saveButton);
    expect(result('Risultato dello scontro 2').value).toBe('added later');
    engine.answer('conflict.write', () => null);
    await user.click(saveButton());
    expect(sentTo(engine, 'conflict.write')).toMatchObject({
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
      engine.answer('repo.status', () => conflictStatus);
      engine.announce({ references: false, files: true });
      return new Promise((done) => {
        end = () => done({ kind: 'conflicts' });
      });
    });
    const user = await openRepository(engine);
    fireEvent.contextMenu(screen.getByTitle('feature/one'));
    await user.click(await screen.findByRole('menuitem', { name: /^Unisci feature\/one in main/ }));
    await openConflict(user);
    await editor().findByText('Scontro 1 di 2');
    end();
    await waitFor(() => expect(screen.queryByText(/Unione di feature\/one/)).toBeNull());
    expect(editor().getByText('Scontro 1 di 2')).toBeDefined();
  });

  it('is found again after opening another repository', async () => {
    const user = await openFirstConflict(engine);
    await user.type(await whenComposing(), 'half an hour of work');
    await switchRepository(user, '/work/other');
    await switchRepository(user, '/work/app');
    await openConflict(user);
    await waitFor(() => expect(resultOfClash().value).toBe('half an hour of work'));
  });

  it('goes on in the same place when git divides the same versions in another way', async () => {
    const user = await openFirstConflict(engine);
    await user.type(await whenComposing(), 'my text');
    const [, clash, ...others] = textContent.parts;
    const joined = {
      kind: 'clash',
      ours: ['first\n', 'mine\n'],
      theirs: ['yours\n'],
      base: null,
    } as const;
    engine.answer('conflict.read', () => ({ ...textContent, parts: [joined, ...others] }));
    await refresh(engine);
    await user.keyboard(' goes on');
    expect(clash?.kind).toBe('clash');
    expect(resultOfClash().value).toBe('my text goes on');
  });

  it('does not end up in other versions, and comes back with its own', async () => {
    const user = await openFirstConflict(engine);
    await user.type(await whenComposing(), 'my text');
    // Un rebase passato a un altro commit, che cambia lo stesso file.
    engine.answer('conflict.read', () => ({ ...shortContent, source: 's2' }));
    await refresh(engine);
    await editor().findByText(/^Le versioni di questo file sono cambiate/);
    // Chi stava scrivendo non sceglie qualcosa con uno spazio.
    await user.keyboard(' goes on');
    expect(resultOfClash().value).toBe('');
    expect(editor().getByRole('status').textContent).toBe('Resta uno scontro da decidere.');
    engine.answer('conflict.read', () => textContent);
    await refresh(engine);
    await waitFor(() => expect(resultOfClash().value).toBe('my text'));
  });

  it('is not replaced by a line clicked above', async () => {
    const user = await openFirstConflict(engine);
    await whenComposing();
    await user.click(box(0));
    await user.type(resultOfClash(), ' corrected');
    expect(resultOfClash().value).toBe('mine 1\nmine 2 corrected');
    await user.click(line('yours'));
    expect(resultOfClash().value).toBe('mine 1\nmine 2 corrected\nyours');
  });

  it('is not left out of the commit without a word', async () => {
    engine.answer('conflict.read', () => shortContent);
    engine.answer('repo.status', () => ({
      ...conflictStatus,
      conflicted: conflictStatus.conflicted.slice(0, 1),
    }));
    const user = await openFirstConflict(engine);
    await whenComposing();
    await user.click(takeAll('topic'));
    engine.answer('repo.status', () => ({ ...savedStatus, conflicted: [] }));
    await user.click(saveButton());
    await waitFor(() => expect(openedFile()).toBeNull());
    await openConflict(user);
    await user.type(await whenComposing(), ' corrected later');
    const conclude = () => user.click(screen.getByRole('button', { name: 'Completa l’unione' }));

    await user.keyboard('{Escape}');
    expect(detailsPanel().getByText('Bozza non salvata')).toBeDefined();
    await conclude();
    await screen.findByText('Andare avanti senza ciò che non hai salvato?');
    await user.click(screen.getByRole('button', { name: 'Torna al file' }));
    await whenComposing();
    expect(countOf(engine, 'paused.continue')).toBe(0);
    await user.click(saveButton());
    await waitFor(() => expect(openedFile()).toBeNull());
    expect(sentTo(engine, 'conflict.write')).toMatchObject({
      text: 'first\nyours corrected later\nlast\n',
    });
    await conclude();
    await waitFor(() => expect(countOf(engine, 'paused.continue')).toBe(1));
  });

  it('is not missing while it is being saved', async () => {
    engine.answer('conflict.read', () => shortContent);
    const conflicted = conflictStatus.conflicted.slice(0, 1);
    engine.answer('repo.status', () => ({ ...conflictStatus, conflicted }));
    const user = await openFirstConflict(engine);
    await whenComposing();
    await user.click(takeAll('topic'));
    let end = () => {};
    engine.answer('conflict.write', () => {
      return new Promise((done) => {
        end = () => done(null);
      });
    });
    await user.click(saveButton());
    // Il file risulta risolto prima che arrivi la risposta.
    engine.answer('repo.status', () => ({ ...savedStatus, conflicted: [] }));
    await refresh(engine);
    await user.click(screen.getByRole('button', { name: 'Completa l’unione' }));
    expect(countOf(engine, 'paused.continue')).toBe(0);
    end();
    await waitFor(() => expect(countOf(engine, 'paused.continue')).toBe(1));
    expect(screen.queryByText('Andare avanti senza ciò che non hai salvato?')).toBeNull();
  });

  it('is not asked about when the file was resolved in another way, or has other versions', async () => {
    const [first] = conflictStatus.conflicted;
    engine.answer('repo.status', () => ({
      ...conflictStatus,
      conflicted: first === undefined ? [] : [first],
    }));
    const user = await openFirstConflict(engine);
    await user.type(await whenComposing(), 'mine');
    engine.answer('repo.status', () => ({ ...savedStatus, conflicted: [] }));
    await user.click(detailsPanel().getByRole('button', { name: 'main' }));
    await user.click(screen.getByRole('button', { name: 'Completa l’unione' }));
    await waitFor(() => expect(countOf(engine, 'paused.continue')).toBe(1));

    await user.type(resultOfClash(), ' again');
    engine.answer('conflict.read', () => ({ ...textContent, source: 's2' }));
    await user.click(screen.getByRole('button', { name: 'Completa l’unione' }));
    await waitFor(() => expect(countOf(engine, 'paused.continue')).toBe(2));
  });

  it('can still be copied when the operation ends elsewhere', async () => {
    engine.answer('undo.next', () => ({ step: 7, change: { kind: 'commit', subject: 'Before' } }));
    const user = await openFirstConflict(engine);
    await user.type(await whenComposing(), 'my own');
    // Qualcuno conclude l'unione dal terminale.
    engine.answer('repo.status', () => cleanStatus);
    engine.refuse('conflict.read', 'files_changed');
    await refresh(engine);
    expect(resultOfClash().value).toBe('my own');
    expect(saveButton().hasAttribute('disabled')).toBe(true);
    await user.click(editor().getByRole('button', { name: 'Copia il risultato' }));
    expect(await navigator.clipboard.readText()).toBe('first\nmy own\njoined\nlast\n');
    // Qui Annulla riguarda il testo, e non l'ultima operazione.
    await user.keyboard('{Control>}z{/Control}');
    await settle();
    expect(countOf(engine, 'undo.last')).toBe(0);
    await user.keyboard('{Escape}');
    expect(openedFile()).toBeNull();
  });

  it('asks before the page goes away, until it is saved or no longer needed', async () => {
    const leave = () => window.dispatchEvent(new Event('beforeunload', { cancelable: true }));
    const user = await openFirstConflict(engine);
    await whenComposing();
    expect(leave()).toBe(true);
    await user.click(takeAll('topic'));
    expect(leave()).toBe(false);
    // Dal terminale qualcuno abbandona l'unione, mentre si guarda il grafo.
    await user.keyboard('{Escape}');
    expect(leave()).toBe(false);
    engine.answer('repo.status', () => cleanStatus);
    await refresh(engine);
    expect(leave()).toBe(true);
  });

  it('closes with the operation, if nothing is missing', async () => {
    await openFirstConflict(engine);
    await whenComposing();
    engine.answer('repo.status', () => cleanStatus);
    await refresh(engine);
    expect(openedFile()).toBeNull();
  });

  it('keeps the mark a file begins with, whatever is chosen', async () => {
    const [, clash, ...others] = shortContent.parts;
    engine.answer('conflict.read', () => ({
      ...shortContent,
      parts: [
        { kind: 'clash', ours: ['\ufeffmine\n'], theirs: ['\ufeffyours\n'], base: null },
        ...others,
      ],
    }));
    expect(clash?.kind).toBe('clash');
    const user = await openFirstConflict(engine);
    await whenComposing();
    await user.click(box(1));
    await user.click(box(0));
    expect(resultOfClash().value).toBe('yours\nmine');
    await user.click(saveButton());
    expect(sentTo(engine, 'conflict.write')).toMatchObject({ text: '\ufeffyours\nmine\nlast\n' });
    fireEvent.change(result('Risultato dalla riga 3'), { target: { value: '' } });
    fireEvent.change(resultOfClash(), { target: { value: '' } });
    await user.click(await waitFor(saveButton));
    // Un file che resta vuoto è vuoto davvero.
    await waitFor(() => expect(sentTo(engine, 'conflict.write')).toMatchObject({ text: '' }));
  });
});
