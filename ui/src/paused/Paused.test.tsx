import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { PausedOperation, WorkTreeStatus } from '../generated/api';
import { LanguageProvider } from '../i18n/language';
import { cleanStatus, commitId, startEngine, type TestEngine } from '../test-engine';
import { Workspace } from '../workspace/Workspace';

const merge: PausedOperation = { kind: 'merge', from: 'topic', commit: commitId('c') };

const conflicts: WorkTreeStatus = {
  ...cleanStatus,
  paused: merge,
  conflicted: [
    { path: 'src/a.ts', conflict: 'both_modified' },
    { path: 'src/b.ts', conflict: 'deleted_by_them' },
  ],
};

let engine: TestEngine;
beforeEach(() => {
  engine = startEngine();
});

async function open(status: WorkTreeStatus) {
  engine.answer('repo.status', () => status);
  render(
    <LanguageProvider language="it">
      <Workspace transport={engine.transport} shell="browser" />
    </LanguageProvider>,
  );
  const user = userEvent.setup();
  await user.type(screen.getByLabelText('Cartella del repository'), '/work/talea');
  await user.click(screen.getByRole('button', { name: 'Apri' }));
  await screen.findByTestId('head');
  return user;
}

function sent(name: string): unknown {
  return engine.calls.findLast((call) => call.name === name)?.input;
}

const button = (name: string | RegExp) => screen.findByRole('button', { name });
const details = () => within(screen.getByRole('complementary', { name: 'Dettaglio' }));

describe('Paused operations', () => {
  it('say what is missing and complete only when everything is resolved', async () => {
    const user = await open(conflicts);
    await screen.findByText('Unione in pausa.');
    expect(screen.getByRole('heading', { name: 'topic in main' })).toBeDefined();
    expect(screen.getAllByText(/Restano 2 file in conflitto/).length).toBeGreaterThan(0);
    const complete = await button('Completa l’unione');
    expect(complete.hasAttribute('disabled')).toBe(true);
    expect(details().getByText('cambiato da entrambi')).toBeDefined();
    expect(details().getByText('eliminato in topic')).toBeDefined();
    // Un commit normale concluderebbe anche l'unione.
    expect(screen.queryByLabelText('Titolo del commit')).toBeNull();

    const [first] = details().getAllByRole('button', { name: 'main' });
    engine.answer('repo.status', () => ({
      ...conflicts,
      conflicted: [],
      resolved: [
        { path: 'src/a.ts', resolution: 'ours' },
        { path: 'src/b.ts', resolution: 'edited' },
      ],
    }));
    await user.click(first as HTMLElement);
    expect(sent('conflict.choose')).toMatchObject({ path: 'src/a.ts', side: 'ours' });
    await details().findByText('versione di main');
    expect(details().getByText('risolto a mano')).toBeDefined();
    // Premuto di nuovo, torna in conflitto.
    const [chosen] = details().getAllByRole('button', { name: 'main', pressed: true });
    await user.click(chosen as HTMLElement);
    expect(sent('conflict.reopen')).toMatchObject({ path: 'src/a.ts' });

    engine.answer('repo.status', () => cleanStatus);
    await user.click(await button('Completa l’unione'));
    expect(sent('paused.continue')).toBeDefined();
    await screen.findByText('topic unito');
    expect(screen.queryByText('Unione in pausa.')).toBeNull();
  });

  it('are abandoned only after a confirmation', async () => {
    const user = await open(conflicts);
    await user.click(await button('Abbandona l’unione'));
    const question = await screen.findByRole('dialog', { name: 'Abbandonare l’unione?' });
    expect(sent('paused.abort')).toBeUndefined();
    engine.answer('repo.status', () => cleanStatus);
    await user.click(within(question).getByRole('button', { name: 'Abbandona l’unione' }));
    expect(sent('paused.abort')).toBeDefined();
    await screen.findByText('Tutto è tornato com’era');
  });

  it('can skip a commit only during a rebase, where the names are not swapped', async () => {
    const paused: PausedOperation = {
      kind: 'rebase',
      branch: 'topic',
      onto: commitId('a'),
      step: 2,
      total: 5,
    };
    const user = await open({ ...conflicts, paused });
    await screen.findByText('Rebase in pausa, commit 2 di 5.');
    // "Nostro" per git è il branch su cui si riparte.
    const [ours] = details().getAllByRole('button', { name: 'main' });
    await user.click(ours as HTMLElement);
    expect(sent('conflict.choose')).toMatchObject({ side: 'ours' });
    engine.answer('paused.skip', () => ({ kind: 'conflicts' }));
    await user.click(await button('Salta questo commit'));
    expect(sent('paused.skip')).toBeDefined();
    await screen.findByText(/^Alcuni file hanno due versioni/);
  });

  it('allow undo only for the choices on conflicts', async () => {
    engine.answer('undo.next', () => ({ kind: 'commit', subject: 'Before' }));
    await open(conflicts);
    const waiting = await button('Annulla');
    expect(waiting.hasAttribute('disabled')).toBe(true);
    expect(waiting.title).toBe('Prima completa o abbandona l’operazione in pausa');
  });

  it('show conflicts even when nothing is paused', async () => {
    await open({ ...conflicts, paused: null });
    await screen.findByText('Le modifiche riprese sono in conflitto.');
    expect(screen.queryByRole('button', { name: /Abbandona/ })).toBeNull();
    expect(details().getAllByRole('button', { name: 'stash' })).toHaveLength(2);
  });

  it('explain why a hook refused to complete them', async () => {
    const user = await open({ ...conflicts, conflicted: [] });
    engine.answer('paused.continue', () => ({ kind: 'refused', output: 'broken tests' }));
    await user.click(await button('Completa l’unione'));
    const refusal = await screen.findByRole('alert');
    expect(refusal.textContent).toContain('broken tests');
  });

  it('ask once which editor to use', async () => {
    const user = await open(conflicts);
    let isKnown = false;
    engine.refuse('conflict.open_editor', 'editor_unknown');
    engine.answer('editor.list', () => [
      { id: 'zed', name: 'Zed' },
      { id: 'notepad', name: 'Notepad' },
    ]);
    engine.answer('editor.choose', () => {
      isKnown = true;
      engine.answer('conflict.open_editor', () => null);
      return null;
    });
    const [edit] = await screen.findAllByRole('button', { name: 'Nell’editor…' });
    await user.click(edit as HTMLElement);
    const question = await screen.findByRole('dialog', { name: 'Con quale editor?' });
    await user.click(within(question).getByLabelText('Notepad'));
    await user.click(within(question).getByRole('button', { name: 'Usa questo' }));
    expect(sent('editor.choose')).toEqual({ editor: 'notepad' });
    expect(isKnown).toBe(true);
    await waitFor(() =>
      expect(engine.calls.filter(({ name }) => name === 'conflict.open_editor')).toHaveLength(2),
    );
  });

  it('refuse to mark a file that still shows both versions', async () => {
    const user = await open(conflicts);
    engine.refuse('conflict.resolve', 'conflict_markers_left');
    const [resolve] = await screen.findAllByRole('button', { name: 'Segna come risolto' });
    await user.click(resolve as HTMLElement);
    expect((await screen.findByRole('alert')).textContent).toContain('<<<<<<<');
  });
});
