import { screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { ChangeRequest, ListedRequest } from '../generated/api';
import { DONE, startEngine, type TestEngine } from '../test-engine';
import { changeRequest, foundRequests, hostedProject, requestSummary } from '../test-requests';
import { commitId, references } from '../test-samples';
import { detailsPanel, openRepository } from '../test-screen';

let engine: TestEngine;
beforeEach(() => {
  localStorage.clear();
  engine = startEngine();
});

const listed: ListedRequest = { request: requestSummary, localBranch: 'feature/one' };

const inputs = (name: string) =>
  engine.calls.filter((call) => call.name === name).map((call) => call.input);
const section = async (name = 'Pull request') =>
  within(await screen.findByRole('region', { name }));
const button = (name: string | RegExp) => detailsPanel().getByRole('button', { name });

/** Apre la richiesta, che il servizio racconta così. */
async function open(user: UserEvent, request: Partial<ChangeRequest> = {}) {
  engine.answer('change_request.read', () => ({
    request: { ...changeRequest, ...request },
    localBranch: 'feature/one',
  }));
  await user.click((await section()).getByRole('button', { name: /^Group notifications/ }));
  await detailsPanel().findByText('The phone kept ringing.');
}

describe('Requests', () => {
  it('are not there when the repository is elsewhere', async () => {
    await openRepository(engine);
    await waitFor(() => expect(inputs('change_request.list')).not.toEqual([]));
    expect(screen.queryByRole('region', { name: 'Pull request' })).toBeNull();
  });

  it('are asked for once when the repository opens', async () => {
    engine.answer('change_request.list', () => foundRequests([listed]));
    await openRepository(engine);
    await section();
    expect(inputs('remote.list')).not.toEqual([]);
    expect(inputs('change_request.list')).toHaveLength(1);
  });

  it('invite to connect an account', async () => {
    const server = 'https://gitlab.com';
    engine.answer('change_request.list', () => ({ kind: 'no_account', service: 'gitlab', server }));
    const user = await openRepository(engine);
    const list = await section('Merge request');
    await user.click(list.getByRole('button', { name: 'Collega GitLab' }));
    expect(await screen.findByRole('dialog', { name: 'Collega GitLab' })).toBeDefined();
  });

  it('are listed, and found by any of their words', async () => {
    const draft = { ...requestSummary, number: 9, title: 'First sketch', isDraft: true };
    const waiting = { ...requestSummary, isWaitingForMe: true, checks: 'failed' } as const;
    engine.answer('change_request.list', () =>
      foundRequests(
        [
          { ...listed, request: waiting },
          { ...listed, request: draft, localBranch: 'pr/9' },
        ],
        113,
      ),
    );
    const user = await openRepository(engine);
    const list = await section();
    const rows = () => list.getAllByRole('listitem').map((row) => row.textContent);
    expect(rows()[0]).toContain('Aspetta la tua revisione');
    expect(rows()[0]).toContain('Controlli: non riuscito');
    expect(rows()[1]).toContain('bozza');
    expect(list.getByText(/^Sono le 2 più recenti di 113/)).toBeDefined();
    await user.type(screen.getByRole('searchbox', { name: 'Trova un branch o un tag' }), 'sketch');
    expect(rows()).toHaveLength(1);
  });

  it('tell who proposes what, and what it changes', async () => {
    engine.answer('change_request.list', () => foundRequests([listed]));
    const user = await openRepository(engine);
    await open(user, {
      body: '<!-- Fill this in -->The phone kept ringing.\r\n\r\nNow it does not.',
      checks: [
        { name: 'lint', state: 'passed', seconds: 40 },
        { name: 'test', state: 'failed', seconds: 90 },
      ],
      reviews: [
        {
          reviewer: { kind: 'person', person: { login: 'marco', name: 'Marco', picture: null } },
          opinion: 'changes_requested',
          text: 'Rename it',
          isOwn: false,
        },
      ],
      obstacle: 'changes_requested',
      comments: 3,
    });
    expect(detailsPanel().getByText('#12')).toBeDefined();
    expect(detailsPanel().getByText('Now it does not.')).toBeDefined();
    expect(detailsPanel().queryByText(/Fill this in/)).toBeNull();
    const checks = within(detailsPanel().getByRole('region', { name: 'Controlli' }));
    // Per primo ciò che non va.
    expect(checks.getAllByRole('listitem').map((row) => row.textContent)).toEqual([
      'testnon riuscito',
      expect.stringMatching(/^lint40/),
    ]);
    expect(detailsPanel().getByText('Rename it')).toBeDefined();
    expect(detailsPanel().getByText('Un revisore ha chiesto delle modifiche.')).toBeDefined();
    expect(detailsPanel().getByText('3 commenti: si leggono su GitHub.')).toBeDefined();

    // Le differenze sono quelle dell'intera richiesta, non dell'ultimo commit.
    const { place } = hostedProject;
    const compared = { commit: commitId('b'), since: commitId('a') };
    expect(inputs('change_request.fetch')).toEqual([
      { repository: '/work/app', place, base: commitId('a'), head: commitId('b') },
    ]);
    await user.click(await detailsPanel().findByTitle(/src\/main\.rs/));
    await waitFor(() =>
      expect(inputs('diff.commit').at(-1)).toMatchObject({ ...compared, path: 'src/main.rs' }),
    );
    await user.keyboard('{Escape}');
    await user.click(button('Apri su GitHub'));
    const page = { kind: 'change_request', place, number: 12 };
    expect(inputs('page.open')).toEqual([{ page }]);
    await user.keyboard('{Escape}');
    expect(detailsPanel().queryByText('#12')).toBeNull();
  });

  it('can be tried, putting aside what is in the way', async () => {
    engine.answer('change_request.list', () => foundRequests([listed]));
    const user = await openRepository(engine);
    await open(user);
    // Il nome del suo branch è già di altri commit: il motore ne ha scelto un altro.
    engine.answer('change_request.check_out', ({ localChanges }) => ({
      branch: 'pr/12-2',
      outcome: localChanges === 'keep' ? { kind: 'blocked', files: ['app.txt'] } : DONE,
      otherCommits: 2,
    }));
    engine.answer('refs.list', () => ({
      ...references,
      head: { kind: 'branch', name: 'pr/12-2', commit: commitId('b') },
    }));
    await user.click(button('Provala: passa al branch'));
    const question = await screen.findByRole('dialog');
    await user.click(within(question).getByRole('button', { name: /^Mettile da parte/ }));
    await detailsPanel().findByText('Ci stai lavorando');
    const others = 'Il branch ha anche 2 commit che nella richiesta non ci sono';
    expect(screen.getByText(new RegExp(`pr/12-2\\. ${others}`))).toBeDefined();
    expect(inputs('change_request.check_out').at(-1)).toMatchObject({
      number: 12,
      head: commitId('b'),
      localChanges: 'put_aside',
    });
  });

  it('stay as the user is seeing them when other commits arrive', async () => {
    engine.answer('change_request.list', () => foundRequests([listed]));
    const user = await openRepository(engine);
    await open(user);
    await detailsPanel().findByTitle(/src\/main\.rs/);
    const newer = { ...requestSummary, head: commitId('d'), title: 'Something else' };
    engine.answer('change_request.read', () => ({
      request: { ...changeRequest, summary: newer },
      localBranch: 'feature/one',
    }));
    engine.refuse('change_request.review', 'change_request_changed');
    await user.click(button('Approva'));
    expect(await detailsPanel().findByText(/^Nel frattempo è cambiata/)).toBeDefined();
    expect(detailsPanel().getByText(requestSummary.title)).toBeDefined();
    for (const name of ['Approva', 'Unisci…', 'Provala: passa al branch']) {
      expect(button(name).matches(':disabled')).toBe(true);
    }
    // I file che si vedono sono ancora quelli dei commit di prima.
    expect(inputs('change_request.fetch')).toHaveLength(1);

    await user.click(button('Mostra com’è adesso'));
    expect(await detailsPanel().findByText('Something else')).toBeDefined();
    expect(detailsPanel().queryByText(/^Nel frattempo è cambiata/)).toBeNull();
    expect(inputs('change_request.fetch').at(-1)).toMatchObject({ head: commitId('d') });
    engine.answer('change_request.review', () => null);
    await user.click(button('Approva'));
    await screen.findByText('Pull request #12 approvata');
    expect(inputs('change_request.review').at(-1)).toMatchObject({ head: commitId('d') });
  });

  it('say so also when they now go into another branch', async () => {
    engine.answer('change_request.list', () => foundRequests([listed]));
    const user = await openRepository(engine);
    await open(user);
    engine.answer('change_request.read', () => ({
      request: { ...changeRequest, summary: { ...requestSummary, into: 'release' } },
      localBranch: 'feature/one',
    }));
    await user.click(button('Unisci…'));
    const question = within(
      await screen.findByRole('dialog', { name: 'Unire feature/one in main?' }),
    );
    await user.click(question.getByRole('button', { name: 'Non ora' }));
    expect(await detailsPanel().findByText(/^Nel frattempo è cambiata/)).toBeDefined();
    expect(button('Unisci…').matches(':disabled')).toBe(true);
  });

  it('show what a stranger wrote for what it is', async () => {
    engine.answer('change_request.list', () => foundRequests([listed]));
    const user = await openRepository(engine);
    // Con un'espressione regolare, questa descrizione terrebbe ferma la finestra per minuti.
    const endless = '<!-- '.repeat(100_000);
    const branch = 'fix\u202egnp';
    await open(user, {
      summary: { ...requestSummary, branch },
      body: `The phone kept ringing.\n\n${endless}`,
    });
    expect(detailsPanel().getByText('U+202E')).toBeDefined();
    await user.click(button('Unisci…'));
    const name = 'Unire fix[U+202E]gnp in main?';
    expect(await screen.findByRole('dialog', { name })).toBeDefined();
  });

  it('can be approved, or sent back with a reason', async () => {
    engine.answer('change_request.list', () => foundRequests([listed]));
    const user = await openRepository(engine);
    await open(user);
    await user.click(button('Approva'));
    expect(await screen.findByText('Pull request #12 approvata')).toBeDefined();
    await user.click(button('Chiedi modifiche…'));
    const question = within(await screen.findByRole('dialog', { name: 'Che cosa va cambiato?' }));
    await user.type(question.getByLabelText('Commento'), '   ');
    await user.click(question.getByRole('button', { name: 'Chiedi modifiche' }));
    expect(inputs('change_request.review')).toHaveLength(1);
    await user.type(question.getByLabelText('Commento'), 'Rename it');
    await user.click(question.getByRole('button', { name: 'Chiedi modifiche' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(inputs('change_request.review').at(-1)).toMatchObject({
      head: commitId('b'),
      verdict: 'request_changes',
      text: 'Rename it',
    });
  });

  it('opened by the user cannot be approved, only said to be ready', async () => {
    const own = { ...requestSummary, isDraft: true };
    engine.answer('change_request.list', () => foundRequests([{ ...listed, request: own }]));
    const user = await openRepository(engine);
    await open(user, { summary: own, isOwn: true, obstacle: 'draft' });
    expect(detailsPanel().queryByRole('button', { name: 'Approva' })).toBeNull();
    expect(detailsPanel().queryByRole('button', { name: 'Unisci…' })).toBeNull();
    await user.click(button('È pronta'));
    expect(await screen.findByText('Pull request #12: ora si può rivedere')).toBeDefined();
  });

  it('are merged as they were seen, and then their branch goes away', async () => {
    engine.answer('change_request.list', () => foundRequests([listed]));
    const user = await openRepository(engine);
    await open(user, { deletesBranch: false });
    engine.refuse('change_request.merge', 'change_request_changed');
    await user.click(button('Unisci…'));
    const question = within(
      await screen.findByRole('dialog', { name: 'Unire feature/one in main?' }),
    );
    await user.selectOptions(question.getByLabelText('Come'), 'squash');
    await user.click(question.getByLabelText('Poi elimina feature/one da origin'));
    await user.click(question.getByRole('button', { name: 'Unisci' }));
    // Resta aperta: chi legge il motivo può ancora scegliere.
    expect((await question.findByRole('alert')).textContent).toContain('altri commit');
    engine.answer('change_request.merge', () => null);
    engine.answer('push.delete_branch', () => ({ kind: 'done' }));
    engine.answer('change_request.list', () => foundRequests([]));
    await user.click(question.getByRole('button', { name: 'Unisci' }));
    expect(await screen.findByText(/^Pull request #12 unita in main/)).toBeDefined();
    expect(inputs('change_request.merge').at(-1)).toEqual({
      place: hostedProject.place,
      number: 12,
      head: commitId('b'),
      into: 'main',
      way: 'squash',
    });
    expect(inputs('push.delete_branch')).toEqual([
      { repository: '/work/app', remote: 'origin', name: 'feature/one', seen: commitId('b') },
    ]);
    expect((await section()).getByText('Nessuna aperta.')).toBeDefined();
    expect(detailsPanel().queryByText('#12')).toBeNull();
  });

  it('explain why their files cannot be shown, and try again', async () => {
    engine.answer('change_request.list', () => foundRequests([listed]));
    engine.refuse('change_request.fetch', 'remote_unreachable');
    const user = await openRepository(engine);
    await open(user);
    await detailsPanel().findByRole('alert');
    // Rileggendola da sé Talea non ci riprova: potrebbe servire una password.
    await user.click(button('Approva'));
    await screen.findByText('Pull request #12 approvata');
    expect(inputs('change_request.fetch')).toHaveLength(1);
    engine.answer('change_request.fetch', ({ base, head }) => ({ commit: head, since: base }));
    await user.click(button('Riprova'));
    expect(await detailsPanel().findByTitle(/src\/main\.rs/)).toBeDefined();
  });

  it('stay as they were when the service does not answer for a while', async () => {
    engine.answer('change_request.list', () => foundRequests([listed]));
    const user = await openRepository(engine);
    await open(user);
    engine.refuse('change_request.list', 'service_unreachable');
    await user.click(button('Approva'));
    await screen.findByText('Pull request #12 approvata');
    expect((await section()).getAllByRole('listitem')).toHaveLength(1);
  });
});
