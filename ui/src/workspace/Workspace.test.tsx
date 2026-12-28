import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { Program, WorkTreeStatus } from '../generated/api';
import { LanguageProvider } from '../i18n/language';
import { startEngine, type TestEngine } from '../test-engine';
import { appInfo, cleanStatus } from '../test-samples';
import { Workspace } from './Workspace';

function show(engine: TestEngine) {
  render(
    <LanguageProvider language="it">
      <Workspace transport={engine.transport} shell="browser" />
    </LanguageProvider>,
  );
  return userEvent.setup();
}

async function openRepository(engine: TestEngine) {
  const user = show(engine);
  await user.type(screen.getByLabelText('Cartella del repository'), '/work/talea');
  await user.click(screen.getByRole('button', { name: 'Apri' }));
  await screen.findByTestId('head');
  return user;
}

const changed: WorkTreeStatus = {
  ...cleanStatus,
  staged: [{ path: 'new.txt', change: { kind: 'renamed', from: 'old.txt' } }],
  unstaged: [{ path: 'src/main.rs', change: { kind: 'modified' } }],
  untracked: ['<img src=x onerror=alert(1)>.txt'],
};

function filter(origin: string, command: string): Program {
  return { kind: 'program', origin, command, version: null, isFromRepository: true };
}

describe('Workspace', () => {
  it('shows branches, commits and the selected commit', async () => {
    const user = await openRepository(startEngine());

    expect(screen.getByTestId('head').textContent).toBe('main');
    const history = screen.getByRole('listbox', { name: 'Storia dei commit' });
    const first = await within(history).findByRole('option', { name: /First commit/ });
    const second = within(history).getByRole('option', { name: /Second commit/ });
    expect(second.getAttribute('aria-selected')).toBe('true');
    await user.click(first);
    const details = screen.getByRole('complementary', { name: 'Dettaglio' });
    expect(await within(details).findByRole('heading', { name: 'First commit' })).toBeDefined();
    expect(within(details).getByText('Nessuno, è il primo commit')).toBeDefined();

    const references = screen.getByRole('navigation', { name: 'Riferimenti' });
    await user.click(within(references).getAllByRole('button', { name: 'main' })[0] ?? first);
    expect(await within(details).findByRole('heading', { name: 'Second commit' })).toBeDefined();
  });

  it('opens a file in place of the graph and goes back', async () => {
    const user = await openRepository(startEngine());
    await user.click(await screen.findByRole('button', { name: /main\.rs/ }));
    const difference = await screen.findByRole('region', { name: 'Differenze' });
    expect(await within(difference).findByText('old')).toBeDefined();

    await user.keyboard('{Escape}');
    expect(screen.queryByRole('region', { name: 'Differenze' })).toBeNull();
  });

  it('lists local changes by group, with file names as plain text', async () => {
    const engine = startEngine();
    engine.answer('repo.status', () => changed);
    await openRepository(engine);

    expect(await screen.findByRole('option', { name: /Modifiche locali: 3 file/ })).toBeDefined();
    const group = (name: RegExp) => screen.getByRole('region', { name });
    expect(within(group(/^In stage/)).getByTitle('Rinominato: new.txt (da old.txt)')).toBeDefined();
    const unstaged = group(/^Non in stage/);
    expect(within(unstaged).getByText('main.rs')).toBeDefined();
    expect(unstaged.textContent).toContain('<img src=x onerror=alert(1)>.txt');
    expect(unstaged.querySelector('img')).toBeNull();
  });

  it('searches the history and shows only the results', async () => {
    const engine = startEngine();
    const user = await openRepository(engine);
    await user.keyboard('/');
    await user.keyboard('first');
    expect(await screen.findByText('1 commit trovato')).toBeDefined();
    const second = screen.getByRole('option', { name: /Second commit/ });
    expect(second.getAttribute('data-dimmed')).toBe('true');

    await user.click(screen.getByRole('button', { name: 'Mostra solo questi' }));
    const { input } = engine.calls.findLast(({ name }) => name === 'history.rows') ?? {};
    expect(input).toMatchObject({ view: { only: { text: 'first' } } });
  });

  it('hides a branch and shows it again', async () => {
    const engine = startEngine();
    const user = await openRepository(engine);
    const [hide] = screen.getAllByRole('button', { name: 'Nascondi dal grafo', hidden: true });
    await user.click(hide ?? document.body);
    const { input } = engine.calls.findLast(({ name }) => name === 'history.rows') ?? {};
    expect(input).toMatchObject({ view: { hidden: ['refs/heads/main'] } });
    await user.click(screen.getByRole('button', { name: '1 branch nascosto' }));
    expect(screen.queryByRole('button', { name: '1 branch nascosto' })).toBeNull();
  });

  it('opens a recent repository and forgets another one', async () => {
    const engine = startEngine();
    let recent = ['/work/talea', '/work/old'].map((path) => ({
      path,
      name: path.replace('/work/', ''),
      openedAt: 0,
    }));
    engine.answer('repo.recent', () => recent);
    engine.answer('repo.forget', ({ path }) => {
      recent = recent.filter((known) => known.path !== path);
      return null;
    });
    const user = show(engine);
    await user.click(await screen.findByRole('button', { name: 'Togli dall’elenco: old' }));
    await waitFor(() => expect(screen.queryByText('/work/old')).toBeNull());
    await user.click(screen.getByRole('button', { name: /^talea/ }));
    expect((await screen.findByTestId('head')).textContent).toBe('main');
  });

  it('keeps the rows still when the local changes arrive after them', async () => {
    const engine = startEngine();
    let arrive = (_: WorkTreeStatus) => {};
    const status = new Promise<WorkTreeStatus>((resolve) => {
      arrive = resolve;
    });
    engine.answer('repo.status', () => status);
    await openRepository(engine);
    const newest = await screen.findByRole('option', { name: /Second commit/ });
    const position = newest.style.top;

    arrive(changed);
    expect(await screen.findByRole('option', { name: /Modifiche locali/ })).toBeDefined();
    expect(newest.isConnected).toBe(true);
    expect(newest.style.top).toBe(position);
  });

  it('asks for trust when files depend on a filter that is off', async () => {
    const engine = startEngine();
    let isTrusted = false;
    engine.answer('repo.status', () => (isTrusted === true ? cleanStatus : changed));
    const chosen = filter('filter.a.clean', 'clean\u202e%f');
    const installed = { ...filter('filter.lfs.clean', 'git-lfs'), isFromRepository: false };
    const programs = [chosen, installed];
    engine.answer('repo.programs', () => ({ isTrusted, usesFilters: true, programs }));
    engine.answer('repo.trust', () => {
      isTrusted = true;
      return null;
    });
    const user = await openRepository(engine);
    // Solo i comandi del repository, con i caratteri invisibili in vista.
    expect((await screen.findByTitle('filter.a.clean')).textContent).toMatch(/cleanU\+202E%f$/);
    expect(screen.queryByTitle('filter.lfs.clean')).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Mi fido di questo repository' }));
    expect(await screen.findByRole('option', { name: 'Nessuna modifica locale' })).toBeDefined();
    // Si conferma ciò che si è visto, non ciò che il repository contiene in quel momento.
    const confirmed = engine.calls.find(({ name }) => name === 'repo.trust')?.input;
    expect(confirmed).toMatchObject({ programs });

    await user.click(screen.getByRole('button', { name: 'talea' }));
    expect(await screen.findByRole('button', { name: 'Non fidarti più' })).toBeDefined();
  });

  it('shows the programs again when they changed before the answer', async () => {
    const engine = startEngine();
    engine.answer('repo.status', () => changed);
    let command = 'seen';
    engine.answer('repo.programs', () => ({
      isTrusted: false,
      usesFilters: true,
      programs: [filter('filter.a.clean', command)],
    }));
    const user = await openRepository(engine);
    expect((await screen.findByTitle('filter.a.clean')).textContent).toMatch(/seen$/);

    command = 'swapped';
    engine.refuse('repo.trust', 'programs_changed');
    await user.click(screen.getByRole('button', { name: 'Mi fido di questo repository' }));
    expect((await screen.findByRole('alert')).textContent).toContain(
      'ha cambiato i suoi programmi',
    );
    await waitFor(() =>
      expect(screen.getByTitle('filter.a.clean').textContent).toMatch(/swapped$/),
    );
  });

  it('explains why a folder cannot be opened', async () => {
    const engine = startEngine();
    engine.answer('repo.open', () => Promise.reject(new Error('connection refused')));
    const user = show(engine);
    await user.type(screen.getByLabelText('Cartella del repository'), '/work/talea');
    await user.click(screen.getByRole('button', { name: 'Apri' }));
    expect((await screen.findByRole('alert')).textContent).toContain('non risponde');
  });

  it('warns about a git version with a known danger', async () => {
    const engine = startEngine();
    const git = { kind: 'available', version: '2.37.2', danger: 'opening' } as const;
    engine.answer('app.info', () => ({ ...appInfo, git }));
    show(engine);
    expect(await screen.findByText(/^Con Git 2.37.2 può bastare aprire/)).toBeDefined();
  });
});
