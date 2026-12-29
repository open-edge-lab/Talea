import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { PausedOperation } from '../generated/api';
import { LanguageProvider } from '../i18n/language';
import { DONE, startEngine, type TestEngine } from '../test-engine';
import { cleanStatus, commitId } from '../test-samples';
import { Workspace } from '../workspace/Workspace';

const merge: PausedOperation = { kind: 'merge', from: 'topic', commit: commitId('c') };

let engine: TestEngine;
beforeEach(() => {
  engine = startEngine();
});

async function open() {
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

/** Due commit da annullare, uno dopo l'altro. */
function twoCommits() {
  const subjects = ['Older', 'Newer'];
  engine.answer('undo.next', () => {
    const subject = subjects.at(-1);
    return subject === undefined
      ? null
      : { step: subjects.length, change: { kind: 'commit', subject } };
  });
  engine.answer('undo.last', () => {
    const subject = subjects.pop() ?? '';
    return {
      change: { kind: 'commit', subject },
      message: null,
      areChoicesStashed: false,
      keptInTrash: [],
    };
  });
}

function undone(): readonly unknown[] {
  return engine.calls.filter(({ name }) => name === 'undo.last').map(({ input }) => input);
}

describe('Undo', () => {
  it('takes back one step for each press, even if the key is held', async () => {
    twoCommits();
    await open();
    await screen.findByTitle('Annulla: commit «Newer»');
    fireEvent.keyDown(document.body, { key: 'z', ctrlKey: true });
    for (let time = 0; time < 5; time += 1) {
      fireEvent.keyDown(document.body, { key: 'z', ctrlKey: true, repeat: true });
    }
    await screen.findByTitle('Annulla: commit «Older»');
    fireEvent.keyDown(document.body, { key: 'z', ctrlKey: true, repeat: true });
    expect(undone()).toMatchObject([{ step: 2 }]);
  });

  it('takes a double click for one', async () => {
    twoCommits();
    const user = await open();
    await user.dblClick(await screen.findByTitle('Annulla: commit «Newer»'));
    await screen.findByTitle('Annulla: commit «Older»');
    expect(undone()).toMatchObject([{ step: 2 }]);
  });

  it('gives the message of a commit back', async () => {
    // Con delle modifiche locali si vede il riquadro del commit.
    engine.answer('repo.status', () => ({ ...cleanStatus, untracked: ['new.txt'] }));
    const change = { kind: 'commit', subject: 'Old' } as const;
    engine.answer('undo.next', () => ({ step: 7, change }));
    engine.answer('undo.last', () => ({
      change,
      message: 'Old\n\nBody',
      areChoicesStashed: false,
      keptInTrash: [],
    }));
    const user = await open();
    const undo = await screen.findByTitle('Annulla: commit «Old»');
    undo.focus();
    await user.keyboard('{Control>}z{/Control}');
    await screen.findByText('Annullato: commit «Old»');
    expect(undone()).toMatchObject([{ step: 7 }]);
    const subject = screen.getByRole<HTMLInputElement>('textbox', { name: 'Titolo del commit' });
    expect(subject.value).toBe('Old');
    expect(screen.getByRole<HTMLTextAreaElement>('textbox', { name: /Descrizione/ }).value).toBe(
      'Body',
    );
  });

  it('is not offered when it would be refused', async () => {
    engine.answer('repo.status', () => ({
      ...cleanStatus,
      paused: merge,
      unstaged: [{ path: 'src/main.rs', change: { kind: 'modified' } }],
    }));
    const user = await open();
    const name = 'Scarta le modifiche: src/main.rs';
    await user.click(await screen.findByRole('button', { name, hidden: true }));
    const question = await screen.findByRole('dialog');
    await user.click(within(question).getByRole('button', { name: 'Scarta' }));
    const notice = await screen.findByText('Modifiche scartate');
    expect(within(notice).queryByRole('button', { name: 'Annulla' })).toBeNull();
  });

  it('is the way back to commits left without a branch', async () => {
    engine.answer('branch.switch', () => ({ ...DONE, strayCommits: 2 }));
    const user = await open();
    const change = { kind: 'switched', to: 'feature/one' } as const;
    engine.answer('undo.next', () => ({ step: 1, change }));
    const references = within(screen.getByRole('navigation', { name: 'Riferimenti' }));
    await user.dblClick(await references.findByTitle('feature/one'));
    const notice = await screen.findByText(/^Ora sei su feature\/one\. 2 commit sono rimasti/);
    await user.click(within(notice).getByRole('button', { name: 'Annulla' }));
    await waitFor(() => expect(undone()).toMatchObject([{ step: 1 }]));
    await act(async () => {});
  });
});
