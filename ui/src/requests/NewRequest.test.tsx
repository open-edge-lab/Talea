import { screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { startEngine, type TestEngine } from '../test-engine';
import {
  changeRequest,
  foundRequests,
  hostedProject,
  requestSummary,
  requestsSection,
} from '../test-requests';
import { cleanStatus, commitId, references } from '../test-samples';
import { detailsPanel, openRepository } from '../test-screen';

let engine: TestEngine;
beforeEach(() => {
  localStorage.clear();
  engine = startEngine();
});

const inputs = (name: string) =>
  engine.calls.filter((call) => call.name === name).map((call) => call.input);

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
    engine.answer('change_request.list', () => foundRequests([]));
    engine.answer('change_request.propose', ({ into }) => ({
      title: into === 'main' ? 'Second commit' : 'For the release',
      body: '',
      commits: 1,
    }));
    const user = await openRepository(engine);
    await user.click(
      (await requestsSection()).getByRole('button', { name: 'Crea una pull request' }),
    );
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
    engine.answer('change_request.list', () =>
      foundRequests([{ request: mine, localBranch: 'topic' }]),
    );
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
    expect(await detailsPanel().findByRole('heading', { name: 'Mine' })).toBeDefined();
  });

  it('keeps what was written when something goes wrong', async () => {
    onTopic();
    engine.answer('change_request.list', () => foundRequests([]));
    engine.refuse('change_request.create', 'service_refused');
    const user = await openRepository(engine);
    await user.click(
      (await requestsSection()).getByRole('button', { name: 'Crea una pull request' }),
    );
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
    engine.answer('change_request.list', () => foundRequests(requests));
    const user = await openRepository(engine);
    await requestsSection();
    await user.click(screen.getByRole('button', { name: /^Push/ }));
    const text = await screen.findByText('Un commit inviato a origin/topic');
    const buttons = within(text).queryAllByRole('button');
    expect(buttons.map(({ textContent }) => textContent)).toEqual(proposed);
  });

  it('explains why there is nothing to propose', async () => {
    engine.answer('change_request.list', () => foundRequests([]));
    const user = await openRepository(engine);
    await user.click(
      (await requestsSection()).getByRole('button', { name: 'Crea una pull request' }),
    );
    expect(await screen.findByText(/^Sei su main: passa al branch/)).toBeDefined();
  });
});
