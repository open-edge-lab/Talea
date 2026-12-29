import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent, { type UserEvent } from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { ChangeRequest, ListedRequest, OpenRequests } from '../generated/api';
import { LanguageProvider } from '../i18n/language';
import { startEngine, type TestEngine } from '../test-engine';
import { changeRequest, hostedProject, requestSummary } from '../test-requests';
import { cleanStatus, commitId, references } from '../test-samples';
import { Workspace } from '../workspace/Workspace';

let engine: TestEngine;
beforeEach(() => {
  localStorage.clear();
  engine = startEngine();
});

const listed: ListedRequest = { request: requestSummary, localBranch: 'feature/one' };

function found(requests: readonly ListedRequest[], total = requests.length): OpenRequests {
  return {
    kind: 'found',
    projects: [hostedProject],
    current: hostedProject,
    usual: 'main',
    requests,
    total,
  };
}

async function show(): Promise<UserEvent> {
  const user = userEvent.setup();
  render(
    <LanguageProvider language="it">
      <Workspace transport={engine.transport} shell="browser" />
    </LanguageProvider>,
  );
  await user.type(screen.getByLabelText('Cartella del repository'), '/work/app');
  await user.click(screen.getByRole('button', { name: 'Apri' }));
  await screen.findByTestId('head');
  return user;
}

const inputs = (name: string) =>
  engine.calls.filter((call) => call.name === name).map((call) => call.input);
const section = async (name = 'Pull request') =>
  within(await screen.findByRole('region', { name }));
const panel = () => within(screen.getByRole('complementary', { name: 'Dettaglio' }));
const button = (name: string | RegExp) => panel().getByRole('button', { name });

/** Apre la richiesta, che il servizio racconta così. */
async function open(user: UserEvent, request: Partial<ChangeRequest> = {}) {
  engine.answer('change_request.read', () => ({
    request: { ...changeRequest, ...request },
    localBranch: 'feature/one',
  }));
  await user.click((await section()).getByRole('button', { name: /^Group notifications/ }));
  await panel().findByText('The phone kept ringing.');
}

describe('Requests', () => {
  it('are not there when the repository is elsewhere', async () => {
    await show();
    await waitFor(() => expect(inputs('change_request.list')).not.toEqual([]));
    expect(screen.queryByRole('region', { name: 'Pull request' })).toBeNull();
  });

  it('invite to connect an account', async () => {
    const server = 'https://gitlab.com';
    engine.answer('change_request.list', () => ({ kind: 'no_account', service: 'gitlab', server }));
    const user = await show();
    const list = await section('Merge request');
    await user.click(list.getByRole('button', { name: 'Collega GitLab' }));
    expect(await screen.findByRole('dialog', { name: 'Collega GitLab' })).toBeDefined();
  });

  it('are listed, and found by any of their words', async () => {
    const draft = { ...requestSummary, number: 9, title: 'First sketch', isDraft: true };
    const waiting = { ...requestSummary, isWaitingForMe: true, checks: 'failed' } as const;
    engine.answer('change_request.list', () =>
      found(
        [
          { ...listed, request: waiting },
          { ...listed, request: draft, localBranch: 'pr/9' },
        ],
        113,
      ),
    );
    const user = await show();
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
    engine.answer('change_request.list', () => found([listed]));
    const user = await show();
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
    expect(panel().getByText('#12')).toBeDefined();
    expect(panel().getByText('Now it does not.')).toBeDefined();
    expect(panel().queryByText(/Fill this in/)).toBeNull();
    const checks = within(panel().getByRole('region', { name: 'Controlli' }));
    // Per primo ciò che non va.
    expect(checks.getAllByRole('listitem').map((row) => row.textContent)).toEqual([
      'testnon riuscito',
      expect.stringMatching(/^lint40/),
    ]);
    expect(panel().getByText('Rename it')).toBeDefined();
    expect(panel().getByText('Un revisore ha chiesto delle modifiche.')).toBeDefined();
    expect(panel().getByText('3 commenti: si leggono su GitHub.')).toBeDefined();

    // Le differenze sono quelle dell'intera richiesta, non dell'ultimo commit.
    const { place } = hostedProject;
    const compared = { commit: commitId('b'), since: commitId('a') };
    expect(inputs('change_request.fetch')).toEqual([
      { repository: '/work/app', place, base: commitId('a'), head: commitId('b') },
    ]);
    await user.click(await panel().findByTitle(/src\/main\.rs/));
    await waitFor(() =>
      expect(inputs('diff.commit').at(-1)).toMatchObject({ ...compared, path: 'src/main.rs' }),
    );
    await user.keyboard('{Escape}');
    await user.click(button('Apri su GitHub'));
    const page = { kind: 'change_request', place, number: 12 };
    expect(inputs('page.open')).toEqual([{ page }]);
    await user.keyboard('{Escape}');
    expect(panel().queryByText('#12')).toBeNull();
  });

  it('can be tried, putting aside what is in the way', async () => {
    engine.answer('change_request.list', () => found([listed]));
    const user = await show();
    await open(user);
    engine.answer('change_request.check_out', ({ localChanges }) =>
      localChanges === 'keep'
        ? { kind: 'blocked', files: ['app.txt'] }
        : { kind: 'done', isWorkStashed: false, strayCommits: 0 },
    );
    engine.answer('refs.list', () => ({
      ...references,
      head: { kind: 'branch', name: 'feature/one', commit: commitId('b') },
    }));
    await user.click(button('Provala: passa al branch'));
    const question = await screen.findByRole('dialog');
    await user.click(within(question).getByRole('button', { name: /^Mettile da parte/ }));
    await panel().findByText('Stai lavorando su questo branch');
    expect(inputs('change_request.check_out').at(-1)).toMatchObject({
      number: 12,
      localChanges: 'put_aside',
    });
  });

  it('can be approved, or sent back with a reason', async () => {
    engine.answer('change_request.list', () => found([listed]));
    const user = await show();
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
    engine.answer('change_request.list', () => found([{ ...listed, request: own }]));
    const user = await show();
    await open(user, { summary: own, isOwn: true, obstacle: 'draft' });
    expect(panel().queryByRole('button', { name: 'Approva' })).toBeNull();
    expect(panel().queryByRole('button', { name: 'Unisci…' })).toBeNull();
    await user.click(button('È pronta'));
    expect(await screen.findByText('Pull request #12: ora si può rivedere')).toBeDefined();
  });

  it('are merged as they were seen, and then their branch goes away', async () => {
    engine.answer('change_request.list', () => found([listed]));
    const user = await show();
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
    engine.answer('change_request.list', () => found([]));
    await user.click(question.getByRole('button', { name: 'Unisci' }));
    expect(await screen.findByText(/^Pull request #12 unita in main/)).toBeDefined();
    expect(inputs('change_request.merge').at(-1)).toEqual({
      place: hostedProject.place,
      number: 12,
      head: commitId('b'),
      way: 'squash',
    });
    expect(inputs('push.delete_branch')).toEqual([
      { repository: '/work/app', remote: 'origin', name: 'feature/one', seen: commitId('b') },
    ]);
    expect((await section()).getByText('Nessuna aperta.')).toBeDefined();
    expect(panel().queryByText('#12')).toBeNull();
  });

  it('explain why their files cannot be shown, and try again', async () => {
    engine.answer('change_request.list', () => found([listed]));
    engine.refuse('change_request.fetch', 'remote_unreachable');
    const user = await show();
    await open(user);
    await panel().findByRole('alert');
    engine.answer('change_request.fetch', ({ base, head }) => ({ commit: head, since: base }));
    await user.click(button('Riprova'));
    expect(await panel().findByTitle(/src\/main\.rs/)).toBeDefined();
  });

  it('stay as they were when the service does not answer for a while', async () => {
    engine.answer('change_request.list', () => found([listed]));
    const user = await show();
    await open(user);
    engine.refuse('change_request.list', 'service_unreachable');
    await user.click(button('Approva'));
    await screen.findByText('Pull request #12 approvata');
    expect((await section()).getAllByRole('listitem')).toHaveLength(1);
  });
});

describe('A new request', () => {
  const onTopic = () => {
    const head = { kind: 'branch', name: 'topic', commit: commitId('a') } as const;
    const topic = { name: 'topic', commit: commitId('a'), upstream: 'origin/topic' };
    const branches = [...references.branches, topic];
    engine.answer('refs.known', () => ({ ...references, head, branches }));
    engine.answer('refs.list', () => ({ ...references, head, branches }));
    engine.answer('repo.status', () => ({ ...cleanStatus, head }));
    engine.answer('push.branch', () => ({
      kind: 'up_to_date',
      to: { remote: 'origin', name: 'topic' },
    }));
  };

  it('sends what is missing, then proposes the branch', async () => {
    onTopic();
    engine.answer('change_request.list', () => found([]));
    engine.answer('change_request.propose', ({ into }) => ({
      title: into === 'main' ? 'Second commit' : 'For the release',
      body: '',
      commits: 1,
    }));
    const user = await show();
    await user.click((await section()).getByRole('button', { name: 'Crea una pull request' }));
    const form = within(await screen.findByRole('dialog', { name: 'Nuova pull request' }));
    const title = form.getByLabelText('Titolo');
    expect(title).toHaveProperty('value', 'Second commit');
    await user.selectOptions(form.getByLabelText('Verso'), 'release');
    await waitFor(() => expect(title).toHaveProperty('value', 'For the release'));
    await user.clear(title);
    await user.type(title, 'Mine');
    // Ciò che si è scritto non si perde cambiando branch.
    await user.selectOptions(form.getByLabelText('Verso'), 'main');
    expect(title).toHaveProperty('value', 'Mine');
    await user.click(form.getByLabelText(/Luca Moretti$/));
    const mine = { ...requestSummary, number: 13, title: 'Mine', branch: 'topic' };
    engine.answer('change_request.list', () => found([{ request: mine, localBranch: 'topic' }]));
    engine.answer('change_request.read', () => ({
      request: { ...changeRequest, summary: mine, isOwn: true },
      localBranch: 'topic',
    }));
    await user.click(form.getByRole('button', { name: 'Crea' }));
    expect(await screen.findByText('Pull request #13 creata su GitHub')).toBeDefined();
    const names = engine.calls.map(({ name }) => name);
    expect(names.indexOf('push.branch')).toBeLessThan(names.indexOf('change_request.create'));
    expect(inputs('change_request.create')).toEqual([
      {
        repository: '/work/app',
        place: hostedProject.place,
        remote: 'origin',
        branch: 'topic',
        into: 'main',
        title: 'Mine',
        body: '',
        isDraft: false,
        reviewers: ['luca-moretti'],
      },
    ]);
    expect(await panel().findByRole('heading', { name: 'Mine' })).toBeDefined();
  });

  it('keeps what was written when something goes wrong', async () => {
    onTopic();
    engine.answer('change_request.list', () => found([]));
    engine.refuse('change_request.create', 'service_refused');
    const user = await show();
    await user.click((await section()).getByRole('button', { name: 'Crea una pull request' }));
    const dialog = () => screen.findByRole('dialog', { name: 'Nuova pull request' });
    const form = within(await dialog());
    await user.type(form.getByLabelText('Descrizione'), 'Because.');
    await user.click(form.getByRole('button', { name: 'Crea' }));
    const again = within(await dialog());
    expect((await again.findByRole('alert')).textContent).toContain('non ha voluto');
    expect(again.getByLabelText('Descrizione')).toHaveProperty('value', 'Because.');
  });

  const topic = { request: { ...requestSummary, branch: 'topic' }, localBranch: 'topic' };
  it.each([
    { requests: [], proposed: ['Crea una pull request'] },
    { requests: [topic], proposed: [] },
  ])('is proposed after a push, unless there is one already', async ({ requests, proposed }) => {
    onTopic();
    const to = { remote: 'origin', name: 'topic' };
    engine.answer('push.branch', () => ({ kind: 'done', to, commits: 1, tags: 0 }));
    engine.answer('change_request.list', () => found(requests));
    const user = await show();
    await section();
    await user.click(screen.getByRole('button', { name: /^Push/ }));
    const text = await screen.findByText('Un commit inviato a origin/topic');
    const buttons = within(text).queryAllByRole('button');
    expect(buttons.map(({ textContent }) => textContent)).toEqual(proposed);
  });

  it('explains why there is nothing to propose', async () => {
    engine.answer('change_request.list', () => found([]));
    const user = await show();
    await user.click((await section()).getByRole('button', { name: 'Crea una pull request' }));
    expect(await screen.findByText(/^Sei su main: passa al branch/)).toBeDefined();
  });
});
