import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { AppInfo, WorkTreeStatus } from '../generated/api';
import { LanguageProvider } from '../i18n/language';
import { appInfo, cleanStatus, fakeTransport, workTree } from '../test-transport';
import type { Transport } from '../transport/transport';
import { Workspace } from './Workspace';

function show(transport: Transport) {
  render(
    <LanguageProvider language="it">
      <Workspace transport={transport} shell="browser" />
    </LanguageProvider>,
  );
}

async function openRepository(path: string) {
  const user = userEvent.setup();
  await user.type(screen.getByLabelText('Cartella del repository'), path);
  await user.click(screen.getByRole('button', { name: 'Apri' }));
}

describe('Workspace', () => {
  it('lists the changed files of a repository by group', async () => {
    const status: WorkTreeStatus = {
      ...cleanStatus,
      upstream: { kind: 'tracked', name: 'origin/main', ahead: 2, behind: 1 },
      staged: [{ path: 'new.txt', change: { kind: 'renamed', from: 'old.txt' } }],
      unstaged: [{ path: 'src/main.rs', change: { kind: 'modified' } }],
      untracked: ['notes.md'],
    };
    show(
      fakeTransport({
        'app.info': appInfo,
        'repo.open': workTree('/work/talea'),
        'repo.status': status,
      }),
    );

    await openRepository('/work/talea');

    expect(await screen.findByTestId('head')).toHaveProperty('textContent', 'main');
    expect(screen.getByText('origin/main: 2 avanti, 1 indietro')).toBeDefined();
    const staged = screen.getByRole('heading', { name: /In stage/ }).parentElement;
    if (staged === null) {
      throw new Error('the group of staged files is missing');
    }
    expect(within(staged).getByText(/new\.txt/).textContent).toContain('(da old.txt)');
    expect(screen.getByText('src/main.rs')).toBeDefined();
    expect(screen.getByText('notes.md')).toBeDefined();
  });

  it('shows file names as plain text', async () => {
    const name = '<img src=x onerror=alert(1)>.txt';
    show(
      fakeTransport({
        'app.info': appInfo,
        'repo.open': workTree('/work/talea'),
        'repo.status': { ...cleanStatus, untracked: [name] },
      }),
    );

    await openRepository('/work/talea');

    expect(await screen.findByText(name)).toBeDefined();
  });

  it('warns about a git with an unsafe clone', async () => {
    const info: AppInfo = {
      ...appInfo,
      git: { kind: 'available', version: '2.37.2', hasUnsafeClone: true },
    };
    show(fakeTransport({ 'app.info': info }));

    expect(await screen.findByText(/Git 2\.37\.2 ha una vulnerabilità critica/)).toBeDefined();
  });
});
