import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent, { type UserEvent } from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { PushOutcome, RemoteDifference, UndecidedPlace } from '../generated/api';
import { LanguageProvider } from '../i18n/language';
import { startEngine, type TestEngine } from '../test-engine';
import { cleanStatus, commitId, references } from '../test-samples';
import { Workspace } from '../workspace/Workspace';

let engine: TestEngine;
beforeEach(() => {
  localStorage.clear();
  engine = startEngine();
});

async function open(): Promise<UserEvent> {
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

const inputs = (name: string) =>
  engine.calls.filter((call) => call.name === name).map((call) => call.input);
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const push = () => screen.findByRole('button', { name: /^Push/ });
const choose = async (user: UserEvent, name: RegExp) => {
  await user.click(button('Altri modi di inviare'));
  await user.click(screen.getByRole('menuitem', { name }));
};
/** Sceglie una voce dal menu di un branch remoto, o di un tag. */
const chooseFor = async (user: UserEvent, title: string, entry: RegExp) => {
  const panel = within(screen.getByRole('navigation', { name: 'Riferimenti' }));
  fireEvent.contextMenu(await panel.findByTitle(title));
  await user.click(await screen.findByRole('menuitem', { name: entry }));
};
const dialog = async (name: string) => within(await screen.findByRole('dialog', { name }));

const to = { remote: 'origin', name: 'main' };
const sent: PushOutcome = { kind: 'done', to, commits: 1, tags: 0 };
const theirs: RemoteDifference = {
  branch: 'main',
  to,
  commit: commitId('9'),
  missing: {
    commits: [{ commit: commitId('9'), subject: 'Close the valve', author: 'Marco Testa' }],
    total: 1,
  },
  isOwnRewrite: false,
};
const own: RemoteDifference = { ...theirs, isOwnRewrite: true };

describe('Push', () => {
  it('says how many commits wait, and how many were sent', async () => {
    engine.answer('refs.distances', () => [{ branch: 'main', ahead: 2, behind: 0 }]);
    engine.answer('push.branch', () => ({ ...sent, commits: 2, tags: 1 }));
    const user = await open();
    const waiting = await screen.findByTitle('2 commit da inviare a origin/main');
    expect(waiting.textContent).toBe('Push2');
    await user.click(waiting);
    await screen.findByText('2 commit inviati a origin/main. E con loro un tag.');
    expect(inputs('push.branch')).toMatchObject([{ withTags: false }]);
    await choose(user, /Invia anche i tag/);
    await waitFor(() => expect(inputs('push.branch').at(-1)).toMatchObject({ withTags: true }));
  });

  it('pulls first, when a colleague was faster', async () => {
    const outcomes: PushOutcome[] = [{ kind: 'behind', difference: theirs }, sent];
    engine.answer('push.branch', () => outcomes.shift() ?? sent);
    const user = await open();
    await user.click(await push());
    const question = await dialog('Nel remoto c’è un commit che non hai');
    question.getByText('Close the valve');
    question.getByText('Marco Testa');
    await user.click(question.getByRole('button', { name: 'Pull, poi Push' }));
    await screen.findByText('Un commit inviato a origin/main');
    expect(inputs('pull.start')).toHaveLength(1);
    expect(inputs('push.branch')).toHaveLength(2);
  });

  it('asks again for the other branches that it has stopped', async () => {
    const outcomes: PushOutcome[] = [{ kind: 'behind', difference: theirs }, sent];
    const user = await open();
    const before = inputs('remote.fetch').length;
    // L'invio passa avanti a ciò che Talea chiedeva da sé dopo il pull.
    let stop = () => {};
    const isStopped = new Promise<void>((resolve) => {
      stop = resolve;
    });
    engine.refuse('remote.fetch', 'change_interrupted', isStopped);
    engine.answer('push.branch', () => {
      const outcome = outcomes.shift() ?? sent;
      if (outcome.kind === 'done') {
        stop();
      }
      return outcome;
    });
    await user.click(await push());
    const question = await dialog('Nel remoto c’è un commit che non hai');
    await user.click(question.getByRole('button', { name: 'Pull, poi Push' }));
    await screen.findByText('Un commit inviato a origin/main');
    await waitFor(() => expect(inputs('remote.fetch').length).toBeGreaterThan(before + 1));
  });

  it('does not push what the pull left in conflict', async () => {
    engine.answer('push.branch', () => ({ kind: 'behind', difference: theirs }));
    engine.answer('pull.start', () => ({ kind: 'conflicts' }));
    const user = await open();
    await user.click(await push());
    const question = await dialog('Nel remoto c’è un commit che non hai');
    await user.click(question.getByRole('button', { name: 'Pull, poi Push' }));
    await waitFor(() => expect(inputs('pull.start')).toHaveLength(1));
    await screen.findByText(/^Alcuni file hanno due versioni/);
    expect(inputs('push.branch')).toHaveLength(1);
  });

  it('proposes to replace the old versions of rewritten commits', async () => {
    engine.answer('push.branch', () => ({ kind: 'behind', difference: own }));
    const later = { ...own, commit: commitId('8') };
    const outcomes: PushOutcome[] = [{ kind: 'behind', difference: later }];
    engine.answer('push.overwrite', () => outcomes.shift() ?? { ...sent, commits: null });
    const user = await open();
    await user.click(await push());
    const title = 'Sovrascrivere origin/main?';
    const question = await dialog(title);
    question.getByText(/Hai riscritto dei commit già inviati/);
    question.getByText('Close the valve');
    // Invio, premuto per abitudine, rinuncia.
    expect(document.activeElement?.textContent).toBe('Lascia com’è');
    await user.click(question.getByRole('button', { name: 'Sovrascrivi il remoto' }));
    // Intanto è arrivato altro: si chiede di nuovo.
    await waitFor(() => expect(inputs('push.overwrite')).toHaveLength(1));
    const again = await dialog(title);
    await user.click(again.getByRole('button', { name: 'Sovrascrivi il remoto' }));
    await screen.findByText('Pubblicato in origin/main');
    const input = { branch: 'main', remote: 'origin', name: 'main' };
    expect(inputs('push.overwrite')).toMatchObject([
      { ...input, seen: commitId('9') },
      { ...input, seen: commitId('8') },
    ]);
  });

  it('overwrites only after showing what would be lost', async () => {
    const difference = { ...theirs, missing: { ...theirs.missing, total: 73 } };
    engine.answer('push.read_overwritten', () => ({ kind: 'ready', difference }));
    const user = await open();
    await choose(user, /Sovrascrivi il branch remoto/);
    const question = await dialog('Sovrascrivere origin/main?');
    question.getByText('e altri 72');
    await user.click(question.getByRole('button', { name: 'Unisci invece le due versioni' }));
    await screen.findByText('Un commit inviato a origin/main');
    expect(inputs('push.overwrite')).toHaveLength(0);
    expect(inputs('pull.start')).toHaveLength(1);
  });

  it('asks where to publish a new branch', async () => {
    const choice: UndecidedPlace = {
      branch: 'main',
      followed: null,
      remotes: ['origin', 'fork'],
      remote: 'fork',
    };
    engine.answer('push.branch', () => ({ kind: 'undecided', choice }));
    const user = await open();
    await user.click(await push());
    const question = await dialog('Pubblica main');
    question.getByText(/È la prima volta che lo invii/);
    expect(question.queryByText(/C’è già/)).toBeNull();
    await user.selectOptions(question.getByLabelText('Remoto'), 'origin');
    question.getByText('C’è già: riceverà i commit che gli mancano.');
    const name = question.getByLabelText(/^Nome nel remoto/);
    await user.clear(name);
    await user.type(name, 'my topic');
    await user.click(question.getByRole('button', { name: 'Pubblica' }));
    await screen.findByText('Pubblicato in origin/my-topic');
    expect(inputs('push.publish')).toMatchObject([{ remote: 'origin', name: 'my-topic' }]);
  });

  it('explains why a branch that follows another one is not sent there', async () => {
    const followed = { remote: 'origin', name: 'develop' };
    const choice = { branch: 'main', followed, remotes: ['origin'], remote: 'origin' };
    engine.answer('push.branch', () => ({ kind: 'undecided', choice }));
    const user = await open();
    await user.click(await push());
    const question = await dialog('Pubblica main');
    question.getByText(/main riceve da origin\/develop, che ha un altro nome/);
    await user.click(question.getByRole('button', { name: 'Non ora' }));
    expect(inputs('push.publish')).toHaveLength(0);
  });

  it('shows the addresses before sending where nobody expects', async () => {
    const sendsTo = ['https://example.com/a.git', 'https://elsewhere.example/\u202Ea.git'];
    const remote = { name: 'origin', url: sendsTo[0] ?? '', sendsTo, updatesBranches: false };
    const outcomes: PushOutcome[] = [
      { kind: 'unconfirmed', remote },
      { kind: 'unconfirmed', remote },
    ];
    engine.answer('push.branch', () => outcomes.shift() ?? sent);
    const user = await open();
    await user.click(await push());
    const refused = await dialog('Controlla dove invii');
    refused.getByText(/inviare a origin, cioè a tutti questi indirizzi/);
    refused.getByText('https://example.com/a.git');
    // I caratteri che cambiano l'ordine di lettura si vedono.
    refused.getByText('U+202E');
    await user.click(refused.getByRole('button', { name: 'Non inviare' }));
    expect(inputs('remote.confirm')).toHaveLength(0);
    expect(inputs('push.branch')).toHaveLength(1);

    await user.click(await push());
    const question = await dialog('Controlla dove invii');
    await user.click(question.getByRole('button', { name: 'Sono giusti, invia' }));
    await screen.findByText('Un commit inviato a origin/main');
    expect(inputs('remote.confirm')).toMatchObject([{ name: 'origin', sendsTo }]);
  });

  it('says when it sends to another remote', async () => {
    const url = 'https://example.com/a.git';
    const remotes = ['fork', 'origin'].map((name) => ({
      name,
      url,
      sendsTo: [url],
      updatesBranches: false,
    }));
    engine.answer('remote.list', () => ({
      remotes,
      current: 'origin',
      sending: 'fork',
      leftOut: [],
    }));
    await open();
    await waitFor(async () =>
      expect((await push()).title).toContain('Invia a fork, non da dove ricevi'),
    );
  });

  it('adds a remote if there is none', async () => {
    const choice: UndecidedPlace = { branch: 'main', followed: null, remotes: [], remote: null };
    const outcomes: PushOutcome[] = [{ kind: 'undecided', choice }];
    engine.answer('push.branch', () => outcomes.shift() ?? sent);
    engine.answer('remote.list', () => ({
      remotes: [],
      current: null,
      sending: null,
      leftOut: [],
    }));
    const user = await open();
    await user.click(await push());
    const question = await dialog('Aggiungi un remoto');
    await user.type(question.getByLabelText(/^Indirizzo/), 'https://example.com/a.git');
    await user.click(question.getByRole('button', { name: 'Aggiungi e scarica' }));
    await screen.findByText('Un commit inviato a origin/main');
    expect(inputs('remote.fetch').at(-1)).toMatchObject({ remote: 'origin' });
  });

  it('shows what the server or a hook wrote', async () => {
    engine.answer('push.branch', () => ({ kind: 'rejected', output: 'main is protected' }));
    const user = await open();
    await user.click(await push());
    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toBe('Il remoto non ha accettato:main is protected');
    engine.answer('push.branch', () => ({ kind: 'refused', output: '2 tests failed' }));
    await user.click(await push());
    await screen.findByText(/Un hook ha fermato l’invio/);
    await screen.findByText('2 tests failed');
  });

  it('does not promise that nothing changed after an interruption', async () => {
    const user = await open();
    engine.refuse('push.branch', 'change_interrupted');
    await user.click(await push());
    await screen.findByText('Interrotto: il remoto potrebbe aver già ricevuto i commit.');
    engine.refuse('push.branch', 'remote_unreachable');
    await user.click(await push());
    await screen.findByRole('alert');
    engine.answer('push.branch', () => ({ kind: 'up_to_date', to }));
    await user.click(button('Riprova'));
    await screen.findByText('Il remoto ha già tutto');
  });

  it('waits until a paused operation is over', async () => {
    const paused = { kind: 'merge', commit: commitId('5'), from: null } as const;
    engine.answer('repo.status', () => ({ ...cleanStatus, paused }));
    await open();
    await waitFor(async () => expect((await push()).hasAttribute('disabled')).toBe(true));
  });
});

describe('Branches and tags of the remote', () => {
  it('deletes a branch after showing what is only there', async () => {
    const branch = { remote: 'origin', name: 'far', commit: commitId('b') };
    engine.answer('refs.list', () => ({ ...references, remoteBranches: [branch] }));
    engine.answer('refs.known', () => ({ ...references, remoteBranches: [branch] }));
    engine.answer('push.read_deleted', () => ({
      commit: commitId('b'),
      onlyThere: theirs.missing,
    }));
    const user = await open();
    await chooseFor(user, 'origin/far', /Elimina da origin/);
    const question = await dialog('Eliminare far da origin?');
    question.getByText('Questo commit si trova solo lì:');
    question.getByText('Close the valve');
    await user.click(question.getByRole('button', { name: 'Elimina dal remoto' }));
    await screen.findByText('far eliminato dal remoto');
    const input = { remote: 'origin', name: 'far', seen: commitId('b') };
    expect(inputs('push.delete_branch')).toMatchObject([input]);
  });

  it('sends a tag, and deletes it', async () => {
    const user = await open();
    await user.click(await screen.findByRole('button', { name: /^Tag/ }));
    await chooseFor(user, 'v1.0', /Invia al remoto/);
    await screen.findByText('Tag v1.0 inviato a origin');
    engine.answer('push.tag', () => ({ kind: 'taken', remote: 'origin' }));
    await chooseFor(user, 'v1.0', /Invia al remoto/);
    await screen.findByText(/In origin c’è già un tag v1.0/);
    engine.answer('push.delete_tag', () => ({ kind: 'changed' }));
    await chooseFor(user, 'v1.0', /Elimina dal remoto/);
    const question = await dialog('Eliminare il tag v1.0 dal remoto?');
    await user.click(question.getByRole('button', { name: 'Elimina dal remoto' }));
    await screen.findByText(/Nel remoto v1.0 non è più quello che vedevi/);
  });
});
