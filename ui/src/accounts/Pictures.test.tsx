import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent, { type UserEvent } from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { CommitId, CommitPicture, HistoryRow } from '../generated/api';
import { LanguageProvider } from '../i18n/language';
import { startEngine, type TestEngine } from '../test-engine';
import { account, commitId, historyRow } from '../test-samples';
import { Workspace } from '../workspace/Workspace';

const PICTURE = 'ab'.repeat(16);
const SOURCE = 'data:image/png;base64,iVBORw0KGgo=';

let engine: TestEngine;
beforeEach(() => {
  localStorage.clear();
  engine = startEngine();
  engine.answer('account.list', () => [account]);
});

async function show(...rows: readonly HistoryRow[]): Promise<UserEvent> {
  if (rows.length > 0) {
    engine.answer('history.rows', () => ({
      revision: 1,
      rowCount: rows.length,
      isComplete: true,
      laneCount: 1,
      headRow: 0,
      rows,
    }));
  }
  const user = userEvent.setup();
  render(
    <LanguageProvider language="it">
      <Workspace transport={engine.transport} shell="browser" />
    </LanguageProvider>,
  );
  await user.type(screen.getByLabelText('Cartella del repository'), '/work/app');
  await user.click(screen.getByRole('button', { name: 'Apri' }));
  await screen.findByTestId('head');
  await screen.findByRole('option', { name: /First commit/ });
  return user;
}

const calls = (name: string) => engine.calls.filter((call) => call.name === name);
/** I commit di cui si è chiesto l'autore, una volta dopo l'altra. */
const asked = () =>
  calls('picture.of_authors').map(({ input }) => (input as { commits: CommitId[] }).commits);

/** Che cosa si vede accanto agli autori nella storia: un'immagine, o le iniziali. */
function shown(): readonly (string | null)[] {
  return screen
    .getAllByRole('option')
    .flatMap((row) => [...row.querySelectorAll('.picture')])
    .map((picture) => picture.querySelector('img')?.src ?? picture.textContent);
}

/** Il servizio conosce solo questi commit, e tutti hanno la stessa immagine. */
function know(...digits: readonly string[]) {
  const known = digits.map(commitId);
  engine.answer('picture.of_authors', ({ commits }): CommitPicture[] =>
    commits
      .filter((commit) => known.includes(commit))
      .map((commit) => ({ commit, picture: PICTURE })),
  );
}

describe('Pictures', () => {
  it('replace the initials of who wrote the commits, asking once for each author', async () => {
    know('a', 'b');
    let arrive = () => {};
    const arrived = new Promise<void>((done) => {
      arrive = done;
    });
    engine.answer('picture.read', async () => {
      await arrived;
      return { kind: 'png', content: 'iVBORw0KGgo=' };
    });
    const user = await show();
    expect(shown()).toEqual(['TU', 'TU']);
    arrive();
    await waitFor(() => expect(shown()).toEqual([SOURCE, SOURCE]));
    expect(asked()).toHaveLength(1);
    expect(asked()[0]).toHaveLength(1);
    expect(calls('picture.read').map(({ input }) => input)).toEqual([{ picture: PICTURE }]);

    await user.click(screen.getByRole('option', { name: /First commit/ }));
    const details = within(screen.getByRole('complementary', { name: 'Dettaglio' }));
    const author = (await details.findByText('Test User')).parentElement;
    expect(author?.querySelector('img')?.src).toBe(SOURCE);
    expect(calls('picture.read')).toHaveLength(1);
  });

  it('are looked for in the oldest commits, which the service is more likely to have', async () => {
    know('c');
    await show(
      historyRow('a', 'Second commit'),
      historyRow('c', 'First commit'),
      historyRow('b', 'Unknown elsewhere'),
    );
    await waitFor(() => expect(shown()).toEqual([SOURCE, SOURCE, SOURCE]));
    expect(asked()).toEqual([[commitId('b')], [commitId('c')]]);
  });

  it('are not asked for without an account, or a service', async () => {
    engine.answer('account.list', () => []);
    await show();
    await new Promise((done) => setTimeout(done, 400));
    expect(asked()).toEqual([]);
    expect(shown()).toEqual(['TU', 'TU']);
  });

  it('stop being asked for when there is nobody to ask', async () => {
    const other = { ...historyRow('c', 'First commit'), author: 'Bruno', authorEmail: 'b@b.b' };
    const user = await show(historyRow('a', 'Second commit'), other);
    await waitFor(() => expect(asked()).toHaveLength(1));
    await user.click(screen.getByRole('option', { name: /Second commit/ }));
    await new Promise((done) => setTimeout(done, 400));
    expect(asked()).toHaveLength(1);
    expect(shown()).toEqual(['TU', 'B']);
  });

  it('leave the initials when they cannot be downloaded', async () => {
    know('a', 'b');
    engine.refuse('picture.read', 'service_unreachable');
    await show();
    await waitFor(() => expect(calls('picture.read')).toHaveLength(1));
    expect(shown()).toEqual(['TU', 'TU']);
  });

  it('show the connected person', async () => {
    const person = { ...account.person, picture: PICTURE };
    engine.answer('account.list', () => [{ ...account, person }]);
    await show();
    const button = await screen.findByRole('button', { name: 'Account collegati' });
    await waitFor(() => expect(button.querySelector('img')?.src).toBe(SOURCE));
  });
});
