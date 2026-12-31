import { screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { startEngine, type TestEngine } from '../test-engine';
import {
  changeRequest,
  foundRequests,
  hostedProject,
  listedRequest,
  openRequest,
  requestSummary,
  requestsSection,
} from '../test-requests';
import { commitId } from '../test-samples';
import { detailsPanel, openRepository } from '../test-screen';

let engine: TestEngine;
beforeEach(() => {
  engine = startEngine();
});

const inputs = (name: string) =>
  engine.calls.filter((call) => call.name === name).map((call) => call.input);
const button = (name: string | RegExp) => detailsPanel().getByRole('button', { name });

describe('Requests', () => {
  it('are not there when the repository is elsewhere', async () => {
    await openRepository(engine);
    await waitFor(() => expect(inputs('change_request.list')).not.toEqual([]));
    expect(screen.queryByRole('region', { name: 'Pull request' })).toBeNull();
  });

  it('are asked for once when the repository opens', async () => {
    engine.answer('change_request.list', () => foundRequests([listedRequest]));
    await openRepository(engine);
    await requestsSection();
    expect(inputs('remote.list')).not.toEqual([]);
    expect(inputs('change_request.list')).toHaveLength(1);
  });

  it('invite to connect an account', async () => {
    const server = 'https://gitlab.com';
    engine.answer('change_request.list', () => ({ kind: 'no_account', service: 'gitlab', server }));
    const user = await openRepository(engine);
    const list = await requestsSection('Merge request');
    await user.click(list.getByRole('button', { name: 'Collega GitLab' }));
    expect(await screen.findByRole('dialog', { name: 'Collega GitLab' })).toBeDefined();
  });

  it('are listed, and found by any of their words', async () => {
    const draft = { ...requestSummary, number: 9, title: 'First sketch', isDraft: true };
    const waiting = { ...requestSummary, isWaitingForMe: true, checks: 'failed' } as const;
    engine.answer('change_request.list', () =>
      foundRequests(
        [
          { ...listedRequest, request: waiting },
          { ...listedRequest, request: draft, localBranch: 'pr/9' },
        ],
        113,
      ),
    );
    const user = await openRepository(engine);
    const list = await requestsSection();
    const rows = () => list.getAllByRole('listitem').map((row) => row.textContent);
    expect(rows()[0]).toContain('Aspetta la tua revisione');
    expect(rows()[0]).toContain('Controlli: non riuscito');
    expect(rows()[1]).toContain('bozza');
    expect(list.getByText(/^Sono le 2 più recenti di 113/)).toBeDefined();
    await user.type(screen.getByRole('searchbox', { name: 'Trova un branch o un tag' }), 'sketch');
    expect(rows()).toHaveLength(1);
  });

  it('tell who proposes what, and what it changes', async () => {
    engine.answer('change_request.list', () => foundRequests([listedRequest]));
    const user = await openRepository(engine);
    await openRequest(engine, user, {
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

  it('stay as the user is seeing them when other commits arrive', async () => {
    engine.answer('change_request.list', () => foundRequests([listedRequest]));
    const user = await openRepository(engine);
    await openRequest(engine, user);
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
    engine.answer('change_request.list', () => foundRequests([listedRequest]));
    const user = await openRepository(engine);
    await openRequest(engine, user);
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
    engine.answer('change_request.list', () => foundRequests([listedRequest]));
    const user = await openRepository(engine);
    // Con un'espressione regolare, questa descrizione terrebbe ferma la finestra per minuti.
    const endless = '<!-- '.repeat(100_000);
    const branch = 'fix\u202egnp';
    await openRequest(engine, user, {
      summary: { ...requestSummary, branch },
      body: `The phone kept ringing.\n\n${endless}`,
    });
    expect(detailsPanel().getByText('U+202E')).toBeDefined();
    await user.click(button('Unisci…'));
    const name = 'Unire fix[U+202E]gnp in main?';
    expect(await screen.findByRole('dialog', { name })).toBeDefined();
  });

  it('explain why their files cannot be shown, and try again', async () => {
    engine.answer('change_request.list', () => foundRequests([listedRequest]));
    engine.refuse('change_request.fetch', 'remote_unreachable');
    const user = await openRepository(engine);
    await openRequest(engine, user);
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
    engine.answer('change_request.list', () => foundRequests([listedRequest]));
    const user = await openRepository(engine);
    await openRequest(engine, user);
    engine.refuse('change_request.list', 'service_unreachable');
    await user.click(button('Approva'));
    await screen.findByText('Pull request #12 approvata');
    expect((await requestsSection()).getAllByRole('listitem')).toHaveLength(1);
  });
});
