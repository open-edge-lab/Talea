import { act, fireEvent, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import {
  box,
  conflictStatus,
  countOf,
  editor,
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
import { openRepository } from '../test-screen';

let engine: TestEngine;
beforeEach(() => {
  engine = startEngine();
  engine.answer('repo.status', () => conflictStatus);
  engine.answer('conflict.read', ({ path }) =>
    path === 'src/a.ts' ? textContent : removedContent,
  );
});

/** `conflict.write` che finisce quando lo dice la prova. Poi il file è risolto. */
function slowSave(): () => Promise<void> {
  let end = () => {};
  engine.answer(
    'conflict.write',
    () =>
      new Promise((done) => {
        end = () => done(null);
      }),
  );
  return async () => {
    engine.answer('repo.status', () => savedStatus);
    end();
    await settle();
  };
}

describe('Working on a conflict', () => {
  it('is used from the keyboard alone', async () => {
    const user = await openFirstConflict(engine);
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
    expect(sentTo(engine, 'conflict.write')).toMatchObject({
      text: 'first\nmine 2\njoined\nadded\nlast\n',
    });
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('region', { name: 'Editor dei conflitti' })).toBeNull();
  });

  it('goes on from the file being looked at, not from the one just saved', async () => {
    const user = await openFirstConflict(engine);
    await whenComposing();
    await user.click(takeAll('topic'));
    const end = slowSave();
    await user.click(saveButton());
    await openConflict(user, 'src/b.ts');
    await end();
    expect(openedFile()).toBe('src/b.ts');
  });

  it('does not come back from the graph when a save ends', async () => {
    const user = await openFirstConflict(engine);
    await whenComposing();
    await user.click(takeAll('topic'));
    const end = slowSave();
    await user.click(saveButton());
    await user.keyboard('{Escape}');
    await end();
    expect(openedFile()).toBeNull();
  });

  it('waits for the file to be read again before saving once more', async () => {
    const user = await openFirstConflict(engine);
    await whenComposing();
    await user.click(takeAll('topic'));
    const end = slowSave();
    await user.click(saveButton());
    fireEvent.change(resultOfClash(), { target: { value: 'typed while saving' } });
    let arrive = () => {};
    engine.answer(
      'conflict.read',
      () =>
        new Promise((done) => {
          arrive = () => done({ ...textContent, isWrittenByHand: true, version: 'v2' });
        }),
    );
    await end();
    expect(editor().getByRole('button', { name: 'Salvo…' }).hasAttribute('disabled')).toBe(true);
    arrive();
    await user.click(await waitFor(saveButton));
    expect(sentTo(engine, 'conflict.write')).toMatchObject({ version: 'v2' });
  });

  it('stays on a file whose whole version could not be chosen', async () => {
    engine.answer('repo.status', () => ({
      ...savedStatus,
      resolved: [{ path: 'src/c.ts', resolution: 'ours' }],
    }));
    const user = await openRepository(engine);
    await openConflict(user, 'src/c.ts');
    engine.refuse('conflict.choose', 'files_changed');
    await user.click(await editor().findByRole('button', { name: 'Eliminalo' }));
    await settle();
    expect(openedFile()).toBe('src/c.ts');
  });

  it('survives a reading that fails once', async () => {
    engine.answer('undo.next', () => ({ step: 7, change: { kind: 'commit', subject: 'Before' } }));
    const user = await openFirstConflict(engine);
    await user.type(await whenComposing(), 'my own');
    engine.refuse('conflict.read', 'git_timed_out');
    engine.refuse('repo.status', 'repository_busy');
    await refresh(engine);
    expect(editor().getByRole('alert')).toBeDefined();
    await user.keyboard(' text');
    expect(resultOfClash().value).toBe('my own text');
    await user.keyboard('{Control>}z{/Control}');
    expect(resultOfClash().value).toBe('');
    expect(countOf(engine, 'undo.last')).toBe(0);
    engine.answer('repo.status', () => conflictStatus);
    engine.answer('conflict.read', () => textContent);
    await refresh(engine);
    expect(editor().queryByRole('alert')).toBeNull();
    expect(document.activeElement).toBe(resultOfClash());
  });

  it('does not take the keyboard from who is writing elsewhere', async () => {
    const user = await openRepository(engine);
    let arrive = () => {};
    engine.answer(
      'conflict.read',
      () =>
        new Promise((done) => {
          arrive = () => done(textContent);
        }),
    );
    await openConflict(user);
    const [search] = screen.getAllByRole('searchbox') as [HTMLElement];
    await user.type(search, 'fix');
    arrive();
    await whenComposing();
    expect(document.activeElement).toBe(search);
    // Un menu a tendina si apre come sempre.
    const elsewhere = document.createElement('select');
    search.after(elsewhere);
    elsewhere.focus();
    expect(fireEvent.keyDown(elsewhere, { key: 'ArrowDown', altKey: true })).toBe(true);
    elsewhere.remove();
  });

  it('leaves the keys to who is composing a character', async () => {
    await openFirstConflict(engine);
    const field = await whenComposing();
    act(() => field.focus());
    fireEvent.change(field, { target: { value: 'に' } });
    field.setSelectionRange(1, 1);
    for (const key of ['ArrowDown', 'Escape', 'Enter']) {
      // La seconda è come la manda Safari, a composizione finita.
      for (const how of [{ isComposing: true }, { keyCode: 229 }]) {
        expect(fireEvent.keyDown(field, { key, ctrlKey: key === 'Enter', ...how })).toBe(true);
      }
    }
    expect(document.activeElement).toBe(field);
    expect(openedFile()).toBe('src/a.ts');
    expect(countOf(engine, 'conflict.write')).toBe(0);
  });

  it('receives what is typed after a step back', async () => {
    const user = await openFirstConflict(engine);
    const field = await whenComposing();
    await user.type(field, 'al');
    // Dopo una pausa comincia un altro passo.
    await act(() => new Promise((done) => setTimeout(done, 1100)));
    await user.type(field, 'l');
    await user.keyboard('{Control>}z{/Control}so');
    expect(field.value).toBe('also');
  });

  it('keeps open the lines where a step back leaves nothing written', async () => {
    const lines = Array.from({ length: 30 }, (_, index) => `line ${index}\n`);
    engine.answer('conflict.read', () => ({
      ...shortContent,
      parts: [...shortContent.parts.slice(0, 2), { kind: 'same', lines }],
    }));
    const user = await openFirstConflict(engine);
    await whenComposing();
    await user.click(
      editor()
        .getAllByRole('button', { name: /27 righe/ })
        .at(-1) as HTMLElement,
    );
    const name = 'Risultato dalla riga 2';
    await user.type(result(name), 'x', { initialSelectionStart: 0, initialSelectionEnd: 0 });
    // Si torna al grafo, e poi di nuovo al file.
    await user.keyboard('{Escape}');
    await openConflict(user);
    await whenComposing();
    await user.click(result(name));
    await user.keyboard('{Control>}z{/Control}');
    expect(document.activeElement).toBe(result(name));
  });

  it('saves one file at a time, however long the keys are held', async () => {
    const paths = ['src/a.ts', 'src/b.ts'];
    const conflicted = paths.map((path) => ({ path, conflict: 'both_modified' as const }));
    engine.answer('repo.status', () => ({ ...conflictStatus, conflicted }));
    engine.answer('conflict.read', () => shortContent);
    const user = await openFirstConflict(engine);
    for (const path of ['src/b.ts', 'src/a.ts']) {
      await openConflict(user, path);
      await whenComposing();
      await user.click(takeAll('topic'));
    }
    engine.answer('conflict.write', () => {
      engine.answer('repo.status', () => ({ ...savedStatus, conflicted: conflicted.slice(1) }));
      return null;
    });
    const hold = async (repeat: boolean) => {
      const target = document.activeElement ?? document.body;
      fireEvent.keyDown(target, { key: 'Enter', ctrlKey: true, repeat });
      await settle();
    };
    await hold(false);
    await waitFor(() => expect(openedFile()).toBe('src/b.ts'));
    await hold(true);
    expect(countOf(engine, 'conflict.write')).toBe(1);
  });
});
