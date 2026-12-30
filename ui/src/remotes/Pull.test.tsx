import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent, { type UserEvent } from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { PausedOperation, PullOutcome } from '../generated/api';
import { LanguageProvider } from '../i18n/language';
import { startEngine, type TestEngine } from '../test-engine';
import { cleanStatus, commitId } from '../test-samples';
import { Workspace } from '../workspace/Workspace';

let engine: TestEngine;
beforeEach(() => {
  localStorage.clear();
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

const sent = (name: string) => engine.calls.filter((call) => call.name === name);
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const choose = async (user: UserEvent, name: RegExp) => {
  await user.click(button('Altri modi di ricevere'));
  await user.click(screen.getByRole('menuitem', { name }));
};
const received = {
  kind: 'done',
  from: 'origin/main',
  isWorkStashed: false,
  keptInTrash: [],
} as const;

describe('Pull', () => {
  it('says how many commits wait, and how many arrived', async () => {
    engine.answer('refs.distances', () => [{ branch: 'main', ahead: 0, behind: 3 }]);
    engine.answer('pull.start', () => ({ ...received, received: 3, withdrawn: 0 }));
    const user = await open();
    const pull = await screen.findByTitle('3 commit da ricevere');
    expect(pull.textContent).toBe('Pull3');
    engine.answer('undo.next', () => ({
      step: 1,
      change: { kind: 'pulled', from: 'origin/main' },
    }));
    await user.click(pull);
    const notice = await screen.findByText('3 commit ricevuti da origin/main');
    expect(within(notice).getByRole('button', { name: 'Annulla' })).toBeDefined();
    expect(screen.getByTitle('Annulla: pull da origin/main')).toBeDefined();
  });

  it('asks for everything else right after, without making anybody wait', async () => {
    engine.answer('pull.start', () => ({ kind: 'up_to_date' }));
    const user = await open();
    const before = sent('remote.fetch').length;
    await user.click(await screen.findByRole('button', { name: /^Pull/ }));
    await waitFor(() => expect(sent('remote.fetch')).toHaveLength(before + 1));
    expect(sent('remote.fetch').at(-1)?.input).toMatchObject({ isAutomatic: true });
    await screen.findByText('Il tuo branch ha già tutto ciò che c’è nel remoto');
  });

  it('says when everything else did not arrive', async () => {
    engine.answer('pull.start', () => ({ ...received, received: 1, withdrawn: 0 }));
    const user = await open();
    // Per esempio perché il server chiede ogni volta una password.
    engine.refuse('remote.fetch', 'access_denied');
    await user.click(await screen.findByRole('button', { name: /^Pull/ }));
    await screen.findByText(
      'Un commit ricevuto da origin/main. Gli altri branch e i tag non sono arrivati: per averli usa “Scarica senza unire”.',
    );
    engine.answer('pull.start', () => ({ kind: 'up_to_date' }));
    engine.answer('remote.fetch', () => 'skipped');
    await user.click(screen.getByRole('button', { name: /^Pull/ }));
    await screen.findByText(
      /^Il tuo branch ha già tutto ciò che c’è nel remoto\. Gli altri branch/,
    );
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('can put the commits of the user after the new ones', async () => {
    const user = await open();
    await choose(user, /Ricevi e metti i tuoi commit dopo/);
    await screen.findByText('Un commit ricevuto da origin/main');
    expect(sent('pull.rebase')).toHaveLength(1);
    expect(sent('pull.start')).toHaveLength(0);
    // Il secondo clic sulla freccia richiude il menu.
    await user.click(button('Altri modi di ricevere'));
    expect(screen.getByRole('menu')).toBeDefined();
    await user.click(button('Altri modi di ricevere'));
    expect(screen.queryByRole('menu')).toBeNull();
  });

  it('cannot be interrupted while it writes the files', async () => {
    let finish: (outcome: PullOutcome) => void = () => {};
    engine.answer('pull.start', () => new Promise((resolve) => (finish = resolve)));
    const activity = {
      operation: 'pull.start',
      remote: 'origin',
      isAutomatic: false,
      question: null,
    };
    const transfer = { phase: 'moving', percent: 42, bytes: null } as const;
    engine.answer('network.read', () => ({ ...activity, transfer }));
    const user = await open();
    await user.click(button('Pull'));
    await screen.findByText('Scarico 42%');
    expect(button('Interrompi')).toBeDefined();
    const joining = { phase: 'joining', percent: null, bytes: null } as const;
    engine.answer('network.read', () => ({ ...activity, transfer: joining }));
    await screen.findByText('Unisco');
    expect(screen.queryByRole('button', { name: 'Interrompi' })).toBeNull();
    finish({ kind: 'up_to_date' });
    await screen.findByText('Il tuo branch ha già tutto ciò che c’è nel remoto');
  });

  it('says what is in the way, and tries again', async () => {
    const user = await open();
    engine.refuse('pull.start', 'files_in_the_way');
    await user.click(button('Pull'));
    await screen.findByRole('alert');
    engine.answer('pull.start', () => ({ kind: 'branch_changed' }));
    await user.click(button('Riprova'));
    await screen.findByText(/sei passato a un altro branch/);
  });

  it('asks before bringing back commits that somebody removed', async () => {
    const commit = commitId('9');
    engine.answer('pull.start', () => ({
      kind: 'rewritten',
      from: { kind: 'remote', remote: 'origin', name: 'main' },
      withdrawn: [{ commit, subject: 'Add a password', author: 'Marco Testa' }],
      last: commit,
      own: 1,
    }));
    const user = await open();
    const name = 'La storia del branch remoto è stata riscritta';
    await user.click(button('Pull'));
    const question = await screen.findByRole('dialog', { name });
    within(question).getByText('Add a password');
    within(question).getByText('Marco Testa');
    await user.click(within(question).getByRole('button', { name: 'Unisci comunque' }));
    await waitFor(() => expect(sent('merge.start')).toHaveLength(1));
    const branch = { kind: 'remote', remote: 'origin', name: 'main' };
    expect(sent('merge.start')[0]?.input).toMatchObject({ branch, localChanges: 'keep' });

    await user.click(button('Pull'));
    const again = await screen.findByRole('dialog', { name });
    await user.click(within(again).getByRole('button', { name: 'Metti i miei dopo i nuovi' }));
    await waitFor(() => expect(sent('pull.rebase')).toHaveLength(1));
    // Quei commit li ha visti: non glielo si chiede di nuovo.
    expect(sent('pull.rebase')[0]?.input).toMatchObject({ withdrawn: commit });
  });

  it('lets the user choose between their changes and those received', async () => {
    const paused: PausedOperation = { kind: 'work_return', stash: commitId('5') };
    const user = await open();
    engine.answer('pull.start', () => {
      engine.answer('repo.status', () => ({
        ...cleanStatus,
        paused,
        conflicted: [{ path: 'config/zones.yaml', conflict: 'both_modified' }],
      }));
      return { kind: 'conflicts' };
    });
    await user.click(button('Pull'));
    await screen.findByText('Pull riuscito.');
    screen.getByText(/Un file che stavi modificando è cambiato anche nel remoto/);
    screen.getByRole('heading', { name: 'Le tue modifiche e quelle arrivate' });
    screen.getByText('cambiato da te e nel remoto');
    expect(button('Pull').hasAttribute('disabled')).toBe(true);
    // Unire altro non si può, scaricare sì.
    await user.click(button('Altri modi di ricevere'));
    expect(screen.queryByRole('menuitem', { name: /Ricevi e unisci/ })).toBeNull();
    await user.keyboard('{Escape}');

    await user.click(screen.getByTitle('Tieni le tue modifiche'));
    expect(sent('conflict.choose')[0]?.input).toMatchObject({ side: 'theirs' });
    engine.answer('paused.abort', () => ({
      kind: 'done',
      isWorkStashed: false,
      isBranchBack: true,
      strayCommits: 0,
      areChoicesStashed: true,
      filesLeftBehind: [],
      keptInTrash: [],
    }));
    await user.click(button('Annulla il pull'));
    const question = await screen.findByRole('dialog', { name: 'Annullare il pull?' });
    await user.click(within(question).getByRole('button', { name: 'Annulla il pull' }));
    await screen.findByText(/Pull annullato: .*Ciò che avevi scritto .* è in Stash\./);
  });

  it('says that the uncommitted changes wait while the commits clash', async () => {
    const paused: PausedOperation = { kind: 'merge', from: 'origin/main', commit: commitId('9') };
    const waiting = { returning: commitId('5'), leftBehind: null };
    engine.answer('repo.status', () => ({ ...cleanStatus, paused }));
    engine.answer('waiting.read', () => waiting);
    await open();
    await screen.findByText(/Le modifiche che non avevi in un commit aspettano da parte/);
  });
});

describe('Automatic check', () => {
  it('can be turned off, and stays off', async () => {
    const user = await open();
    await waitFor(() => expect(sent('remote.fetch')).toHaveLength(1));
    await choose(user, /Smetti di controllare/);
    await screen.findByText('Il remoto si controlla solo quando lo chiedi');
    expect(localStorage.getItem('talea.automatic-fetch')).toBe('off');
    await choose(user, /Controlla da solo/);
    await waitFor(() => expect(sent('remote.fetch')).toHaveLength(2));
  });
});
