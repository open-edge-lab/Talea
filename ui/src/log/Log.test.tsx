import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { LoggedCommand } from '../generated/api';
import { LanguageProvider } from '../i18n/language';
import { startEngine, type TestEngine } from '../test-engine';
import { Workspace } from '../workspace/Workspace';

const status: LoggedCommand = {
  id: 1,
  operation: 'repo.status',
  request: 'a-1',
  startedAt: 0,
  arguments: ['status', '--porcelain=v2'],
  files: [],
  fileCount: 0,
  hasInput: false,
  isChange: false,
  ending: { elapsedMs: 40, outcome: { kind: 'exited', code: 0 }, answer: '' },
};

const merge: LoggedCommand = {
  ...status,
  id: 2,
  operation: 'merge.start',
  request: 'a-2',
  arguments: ['merge', '--no-edit', 'topic'],
  isChange: true,
  ending: null,
};

const conflict: LoggedCommand = {
  ...merge,
  ending: {
    elapsedMs: 1250,
    outcome: { kind: 'exited', code: 1 },
    answer: 'CONFLICT (content): Merge conflict in shared.txt',
  },
};

const discard: LoggedCommand = {
  ...status,
  id: 3,
  operation: 'discard.files',
  request: 'a-3',
  arguments: ['restore', '--worktree'],
  files: ['README.md'],
  fileCount: 21,
  isChange: true,
};

/** Il motore racconta un gruppo di novità per ogni domanda. */
function telling(...news: readonly (readonly LoggedCommand[])[]): TestEngine {
  const engine = startEngine();
  let told = 0;
  engine.answer('commands.read', () => {
    const commands = news[told] ?? [];
    told += 1;
    return { revision: told, commands };
  });
  return engine;
}

function questions({ calls }: TestEngine): readonly unknown[] {
  return calls.filter(({ name }) => name === 'commands.read').map(({ input }) => input);
}

async function openLog(engine: TestEngine) {
  render(
    <LanguageProvider language="it">
      <Workspace transport={engine.transport} shell="browser" />
    </LanguageProvider>,
  );
  const user = userEvent.setup();
  await user.type(screen.getByLabelText('Cartella del repository'), '/work/talea');
  await user.click(screen.getByRole('button', { name: 'Apri' }));
  await user.click(await screen.findByRole('button', { name: 'Log' }));
  const log = await screen.findByRole('region', { name: 'Comandi Git eseguiti' });
  return { user, log };
}

function edge(): HTMLElement {
  return screen.getByRole('separator', { name: 'Comandi Git eseguiti' });
}

const INITIAL_HEIGHT = window.innerHeight;

function resizeWindow(height: number): void {
  window.innerHeight = height;
  act(() => void window.dispatchEvent(new Event('resize')));
}

describe('the log', () => {
  beforeEach(() => localStorage.clear());
  afterEach(() => resizeWindow(INITIAL_HEIGHT));

  it('shows the commands that change the repository, or all of them', async () => {
    const { user, log } = await openLog(telling([status, merge, discard]));
    expect(await within(log).findByText('git merge --no-edit topic')).toBeDefined();
    expect(within(log).getByRole('heading', { name: /Unione/ })).toBeDefined();
    expect(within(log).getByText('git restore --worktree -- README.md')).toBeDefined();
    expect(within(log).getByText('e altri 20 file')).toBeDefined();
    expect(within(log).queryByText(/git status/)).toBeNull();
    await user.click(within(log).getByRole('button', { name: 'Tutti' }));
    expect(within(log).getByText('git status --porcelain=v2')).toBeDefined();
    expect(within(log).getByRole('heading', { name: /Lettura: repo.status/ })).toBeDefined();
  });

  it('follows a command until it ends, and shows why it was refused', async () => {
    const { log } = await openLog(telling([merge], [conflict]));
    expect(await within(log).findByText('in corso…')).toBeDefined();
    expect(await within(log).findByText('uscita 1', {}, { timeout: 3000 })).toBeDefined();
    expect(within(log).queryByText('in corso…')).toBeNull();
    expect(within(log).getByText('1,3 s')).toBeDefined();
    const answer = within(log).getByText(/CONFLICT/);
    expect(answer.closest('details')?.open).toBe(true);
  });

  it('grows upwards, and remembers its height', async () => {
    const { user } = await openLog(telling([merge]));
    edge().focus();
    await user.keyboard('{ArrowUp}{ArrowUp}{ArrowDown}');
    expect(edge().getAttribute('aria-valuenow')).toBe('256');
    await user.click(screen.getByRole('button', { name: 'Log' }));
    await user.click(screen.getByRole('button', { name: 'Log' }));
    expect(edge().getAttribute('aria-valuenow')).toBe('256');
  });

  it('is as tall as the window allows, and shrinks right away', async () => {
    localStorage.setItem('talea.log.height', '700');
    const { user } = await openLog(telling([merge]));
    expect(edge().getAttribute('aria-valuenow')).toBe(String(window.innerHeight - 200));
    resizeWindow(500);
    expect(edge().getAttribute('aria-valuemax')).toBe('300');
    edge().focus();
    await user.keyboard('{ArrowUp}{ArrowDown}');
    expect(edge().getAttribute('aria-valuenow')).toBe('284');
  });

  it('is reduced to a bar with the last command, and opened again', async () => {
    const { user, log } = await openLog(telling([merge, discard]));
    const title = within(log).getByRole('button', { name: 'Comandi Git eseguiti' });
    expect(await within(log).findByText('git merge --no-edit topic')).toBeDefined();
    await user.click(title);
    expect(title.getAttribute('aria-expanded')).toBe('false');
    expect(title.closest('header')?.textContent).toContain('git restore --worktree -- README.md');
    expect(within(log).queryByRole('button', { name: 'Tutti' })).toBeNull();
    await user.click(title);
    expect(title.getAttribute('aria-expanded')).toBe('true');
    expect(edge().getAttribute('aria-valuenow')).toBe('240');
  });

  it('is reduced from its edge too, and the button below opens it again', async () => {
    localStorage.setItem('talea.log.height', '100');
    const { user, log } = await openLog(telling([merge]));
    const title = within(log).getByRole('button', { name: 'Comandi Git eseguiti' });
    edge().focus();
    await user.keyboard('{ArrowDown}');
    expect(title.getAttribute('aria-expanded')).toBe('false');
    const button = screen.getByRole('button', { name: 'Log' });
    expect(button.getAttribute('aria-pressed')).toBe('false');
    await user.click(button);
    expect(title.getAttribute('aria-expanded')).toBe('true');
    await user.keyboard('{ArrowUp}');
    expect(edge().getAttribute('aria-valuenow')).toBe('100');
  });

  it('asks only while someone is looking', async () => {
    const engine = telling([merge]);
    const { user, log } = await openLog(engine);
    await within(log).findByText('git merge --no-edit topic');
    await user.click(within(log).getByRole('button', { name: 'Chiudi il log' }));
    expect(screen.queryByRole('region', { name: 'Comandi Git eseguiti' })).toBeNull();
    const asked = questions(engine).length;
    await new Promise((done) => setTimeout(done, 1300));
    expect(questions(engine).length).toBe(asked);
    // Riaprendolo si riparte da capo: il motore ricorda tutto.
    await user.click(screen.getByRole('button', { name: 'Log' }));
    expect(questions(engine).at(-1)).toMatchObject({ after: 0 });
  });
});
