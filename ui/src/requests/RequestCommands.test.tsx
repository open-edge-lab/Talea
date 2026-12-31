import { screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { DONE, startEngine, type TestEngine } from '../test-engine';
import {
  foundRequests,
  hostedProject,
  listedRequest,
  openRequest,
  requestSummary,
  requestsSection,
} from '../test-requests';
import { commitId, references } from '../test-samples';
import { detailsPanel, openRepository } from '../test-screen';

let engine: TestEngine;
beforeEach(() => {
  engine = startEngine();
  engine.answer('change_request.list', () => foundRequests([listedRequest]));
});

const inputs = (name: string) =>
  engine.calls.filter((call) => call.name === name).map((call) => call.input);
const button = (name: string | RegExp) => detailsPanel().getByRole('button', { name });

describe('A request', () => {
  it('can be tried, putting aside what is in the way', async () => {
    const user = await openRepository(engine);
    await openRequest(engine, user);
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

  it('can be approved, or sent back with a reason', async () => {
    const user = await openRepository(engine);
    await openRequest(engine, user);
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
    engine.answer('change_request.list', () => foundRequests([{ ...listedRequest, request: own }]));
    const user = await openRepository(engine);
    await openRequest(engine, user, { summary: own, isOwn: true, obstacle: 'draft' });
    expect(detailsPanel().queryByRole('button', { name: 'Approva' })).toBeNull();
    expect(detailsPanel().queryByRole('button', { name: 'Unisci…' })).toBeNull();
    await user.click(button('È pronta'));
    expect(await screen.findByText('Pull request #12: ora si può rivedere')).toBeDefined();
  });

  it('are merged as they were seen, and then their branch goes away', async () => {
    const user = await openRepository(engine);
    await openRequest(engine, user, { deletesBranch: false });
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
    expect((await requestsSection()).getByText('Nessuna aperta.')).toBeDefined();
    expect(detailsPanel().queryByText('#12')).toBeNull();
  });
});
