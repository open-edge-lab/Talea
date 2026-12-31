import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import {
  box,
  conflictStatus,
  editor,
  line,
  openConflict,
  openFirstConflict,
  removedContent,
  result,
  saveButton,
  sentTo,
  textContent,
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

describe('Conflict editor', () => {
  it('composes a file from both sides, and goes on to the next one', async () => {
    const user = await openFirstConflict(engine);
    await editor().findByText('Restano 2 scontri da decidere.');
    expect(saveButton().hasAttribute('disabled')).toBe(true);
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
      ...conflictStatus,
      conflicted: conflictStatus.conflicted.slice(1),
      resolved: [{ path: 'src/a.ts', resolution: 'edited' }],
    }));
    await user.click(saveButton());
    expect(sentTo(engine, 'conflict.write')).toMatchObject({
      path: 'src/a.ts',
      text: 'first\nmine 1\nmine 2\njoined\nlast\n',
      version: 'v1',
    });
    // Il file successivo lo ha eliminato una parte.
    await editor().findByText('topic ha eliminato questo file, main lo ha cambiato.');
    engine.answer('repo.status', () => ({ ...conflictStatus, conflicted: [] }));
    await user.click(editor().getByRole('button', { name: 'Eliminalo' }));
    expect(sentTo(engine, 'conflict.choose')).toMatchObject({ path: 'src/b.ts', side: 'theirs' });
    await waitFor(() =>
      expect(screen.queryByRole('region', { name: 'Editor dei conflitti' })).toBeNull(),
    );
  });

  it('takes a whole side at once, and starts over', async () => {
    const user = await openFirstConflict(engine);
    await user.click(await editor().findByRole('button', { name: 'Prendi tutto da topic' }));
    expect(result('Risultato dello scontro 1').value).toBe('yours');
    expect(result('Risultato dello scontro 2').value).toBe('added');
    await user.click(editor().getByRole('button', { name: 'Ricomincia' }));
    expect(editor().getByText('Restano 2 scontri da decidere.')).toBeDefined();
    // Anche ricominciare si può annullare.
    await user.keyboard('{Control>}z{/Control}');
    expect(result('Risultato dello scontro 2').value).toBe('added');
  });

  it('says what two versions that look the same have of different', async () => {
    engine.answer('conflict.read', () => ({
      ...textContent,
      parts: [
        { kind: 'clash', ours: ['one\r\n'], theirs: ['one\n'], base: null },
        { kind: 'clash', ours: ['two\r\n'], theirs: ['two'], base: null },
      ],
    }));
    const user = await openFirstConflict(engine);
    expect((await editor().findAllByText('a capo CRLF')).length).toBe(1);
    expect(editor().getByText('a capo LF')).toBeDefined();
    expect(editor().getByText('senza a capo alla fine')).toBeDefined();
    // Una riga di qua e una di là: nessuna delle due versioni andava a capo in due modi.
    await user.click(box(1));
    expect(editor().queryByText(/va a capo in due modi/)).toBeNull();
    await user.click(box(2));
    expect(editor().getByText(/va a capo in due modi/)).toBeDefined();
    await user.click(editor().getByRole('button', { name: 'Tutto LF' }));
    await user.click(saveButton());
    expect(sentTo(engine, 'conflict.write')).toMatchObject({ text: 'one\ntwo\n' });
  });

  it('says who changed what also to who does not see the colours', async () => {
    await openFirstConflict(engine);
    const second = await editor().findByRole('group', { name: 'Scontro 2 di 2' });
    const theirs = within(second).getByRole('group', { name: 'topic' });
    expect(within(theirs).getByRole('checkbox', { name: 'Prendi queste righe' })).toBe(box(3));
    // Una parte già unita, sopra e nel risultato.
    expect(editor().getAllByTitle('Cambiato da una parte sola: topic')).toHaveLength(2);
  });

  it('can keep neither side of a clash', async () => {
    const user = await openFirstConflict(engine);
    await user.click(await editor().findByRole('checkbox', { name: 'Nessuna delle due' }));
    const first = result('Risultato dello scontro 1');
    expect(first.placeholder).toBe('Nessuna riga: qui si tolgono');
    expect(editor().getByText('Resta uno scontro da decidere.')).toBeDefined();
    await user.click(box(1));
    expect(first.value).toBe('yours');
  });

  it('can leave one empty line, or none', async () => {
    const user = await openFirstConflict(engine);
    const first = await waitFor(() => result('Risultato dello scontro 1'));
    await user.type(first, '{Enter}');
    await user.click(box(2));
    const composed = async () => {
      await user.click(saveButton());
      return (sentTo(engine, 'conflict.write') as { text: string }).text;
    };
    expect(await composed()).toBe('first\n\njoined\nlast\n');
    await user.type(first, '{Delete}');
    expect(first.placeholder).toBe('Nessuna riga: qui si tolgono');
    expect(await composed()).toBe('first\njoined\nlast\n');
  });

  it('says what saving would replace', async () => {
    engine.answer('conflict.read', () => ({ ...textContent, isWrittenByHand: true }));
    const user = await openFirstConflict(engine);
    await editor().findByText(/c’è già qualcosa scritto a mano/);
    await user.click(editor().getByRole('button', { name: 'Guarda il file com’è' }));
    await screen.findByRole('region', { name: 'Differenze' });
  });

  it('points out what the encoding of the file cannot hold', async () => {
    engine.answer('conflict.read', () => ({ ...textContent, encoding: 'windows-1252' }));
    const user = await openFirstConflict(engine);
    await user.click(await editor().findByRole('button', { name: 'Prendi tutto da topic' }));
    const last = result('Risultato dalla riga 5');
    fireEvent.change(last, { target: { value: 'last → 漢' } });
    expect(editor().getByRole('status').textContent).toMatch(/non esiste → 漢/);
    expect(saveButton().hasAttribute('disabled')).toBe(true);
    fireEvent.change(last, { target: { value: 'last €' } });
    expect(saveButton().hasAttribute('disabled')).toBe(false);
  });

  it('asks for a whole version where lines cannot be joined', async () => {
    engine.answer('conflict.read', () => ({
      ...removedContent,
      reason: 'binary',
      conflict: 'both_modified',
      isWrittenByHand: true,
    }));
    const user = await openFirstConflict(engine);
    await editor().findByText(/Non è un file di testo/);
    editor().getByText(/c’è già qualcosa scritto a mano/);
    await user.click(editor().getByRole('button', { name: 'Tieni la versione di topic' }));
    expect(sentTo(engine, 'conflict.choose')).toMatchObject({ path: 'src/a.ts', side: 'theirs' });
  });

  it('says which choice deletes the file, also when it was already resolved', async () => {
    engine.answer('repo.status', () => ({
      ...conflictStatus,
      resolved: [{ path: 'src/c.ts', resolution: 'ours' }],
    }));
    const user = await openRepository(engine);
    await openConflict(user, 'src/c.ts');
    await editor().findByText(/^Già risolto/);
    expect(editor().getByRole('button', { name: 'Eliminalo' })).toBeDefined();
    await user.click(editor().getByRole('button', { name: 'Tieni il file con le modifiche' }));
    expect(sentTo(engine, 'conflict.choose')).toMatchObject({ path: 'src/c.ts', side: 'ours' });
  });
});
