import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { FileDifference, WorkTreeStatus } from '../generated/api';
import { LanguageProvider } from '../i18n/language';
import { startEngine, type TestEngine } from '../test-engine';
import { cleanStatus } from '../test-samples';
import { Workspace } from '../workspace/Workspace';

const status: WorkTreeStatus = {
  ...cleanStatus,
  unstaged: [{ path: 'a.txt', change: { kind: 'modified' } }],
  staged: [{ path: 'new.txt', change: { kind: 'renamed', from: 'old.txt' } }],
};
const difference: FileDifference = {
  kind: 'text',
  parts: [
    { kind: 'same', lines: ['first'] },
    { kind: 'removed', lines: ['second', 'third'] },
    { kind: 'added', lines: ['SECOND'] },
    { kind: 'same', lines: ['fourth'] },
    { kind: 'added', lines: ['fifth'] },
  ],
  oldEndsWithNewline: true,
  newEndsWithNewline: true,
  version: 'v7',
};

let engine: TestEngine;
beforeEach(() => {
  engine = startEngine();
  engine.answer('repo.status', () => status);
  engine.answer('diff.unstaged', () => difference);
  engine.answer('diff.staged', () => difference);
});

/** Apre un file dal pannello delle modifiche locali. */
async function open(file: string) {
  render(
    <LanguageProvider language="it">
      <Workspace transport={engine.transport} shell="browser" />
    </LanguageProvider>,
  );
  const user = userEvent.setup();
  await user.type(screen.getByLabelText('Cartella del repository'), '/work/talea');
  await user.click(screen.getByRole('button', { name: 'Apri' }));
  await user.click(await screen.findByRole('button', { name: file }));
  const view = await screen.findByRole('region', { name: 'Differenze' });
  await within(view).findAllByRole('checkbox');
  return { user, view: within(view) };
}

function sent(name: string): unknown {
  return engine.calls.findLast((call) => call.name === name)?.input;
}

const line = (text: string) => screen.getByRole('checkbox', { name: new RegExp(`${text}$`) });

describe('Lines of a difference', () => {
  it('are chosen one by one or as a range, then staged', async () => {
    const { user, view } = await open('a.txt');
    await user.click(line('third'));
    expect(view.getByRole('status').textContent).toBe('1 riga scelta');
    await user.keyboard('{Shift>}');
    await user.click(line('fifth'));
    await user.keyboard('{/Shift}');
    await user.click(line('SECOND'));
    expect(view.getByRole('status').textContent).toBe('2 righe scelte');

    // Con una scelta i comandi dei blocchi si nascondono, ma nella prova restano nel documento.
    const buttons = view.getAllByRole('button', { name: 'Metti in stage' });
    await user.click(buttons.at(-1) ?? document.body);
    expect(sent('stage.lines')).toMatchObject({
      path: 'a.txt',
      lines: { removed: [3], added: [4] },
      version: 'v7',
    });
  });

  it('are chosen with the keyboard', async () => {
    const { user } = await open('a.txt');
    line('second').focus();
    await user.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(line('third'));
    await user.keyboard(' {Shift>}{ArrowDown}{/Shift}');
    expect(line('third').getAttribute('aria-checked')).toBe('true');
    expect(line('SECOND').getAttribute('aria-checked')).toBe('true');
    expect(line('second').getAttribute('aria-checked')).toBe('false');
    expect(document.activeElement).toBe(line('SECOND'));
  });

  it('move in blocks, and leave the stage with the previous name', async () => {
    const { user, view } = await open('new.txt');
    expect(view.queryByRole('button', { name: 'Scarta' })).toBeNull();
    const [first] = view.getAllByRole('button', { name: 'Togli dallo stage' });
    await user.click(first ?? document.body);
    expect(sent('unstage.lines')).toMatchObject({
      path: 'new.txt',
      previousPath: 'old.txt',
      lines: { removed: [2, 3], added: [2] },
    });
  });

  it('are discarded only after a confirmation', async () => {
    const { user, view } = await open('a.txt');
    const [first] = view.getAllByRole('button', { name: 'Scarta' });
    await user.click(first ?? document.body);
    const question = screen.getByRole('dialog', { name: 'Scartare queste 3 righe?' });
    expect(sent('discard.lines')).toBeUndefined();
    await user.click(within(question).getByRole('button', { name: 'Scarta' }));
    expect(sent('discard.lines')).toMatchObject({ lines: { removed: [2, 3], added: [2] } });
  });

  it('forget the choice when the difference changes', async () => {
    const { user, view } = await open('a.txt');
    await user.click(line('third'));
    engine.answer('diff.unstaged', () => ({ ...difference, version: 'v8' }));
    engine.announce({ references: false, files: true });
    await waitFor(() => expect(view.queryByRole('status')).toBeNull());
    expect(line('third').getAttribute('aria-checked')).toBe('false');
  });

  it('cannot be chosen in a commit', async () => {
    const { user } = await open('a.txt');
    await user.keyboard('{Escape}');
    await user.click(await screen.findByRole('option', { name: /First commit/ }));
    await user.click(await screen.findByRole('button', { name: /main\.rs/ }));
    await screen.findByText('old');
    expect(screen.queryByRole('checkbox')).toBeNull();
  });
});
