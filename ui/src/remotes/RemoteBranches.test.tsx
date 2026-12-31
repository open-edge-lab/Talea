import { fireEvent, screen, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import { startEngine, type TestEngine } from '../test-engine';
import { commitId, references } from '../test-samples';
import { openRepository } from '../test-screen';

let engine: TestEngine;
beforeEach(() => {
  engine = startEngine();
});

const inputs = (name: string) =>
  engine.calls.filter((call) => call.name === name).map((call) => call.input);
const dialog = async (name: string) => within(await screen.findByRole('dialog', { name }));
/** Sceglie una voce dal menu di un branch remoto, o di un tag. */
const chooseFor = async (user: UserEvent, title: string, entry: RegExp) => {
  const panel = within(screen.getByRole('navigation', { name: 'Riferimenti' }));
  fireEvent.contextMenu(await panel.findByTitle(title));
  await user.click(await screen.findByRole('menuitem', { name: entry }));
};

describe('Branches and tags of the remote', () => {
  it('deletes a branch after showing what is only there', async () => {
    const branch = { remote: 'origin', name: 'far', commit: commitId('b') };
    engine.answer('refs.list', () => ({ ...references, remoteBranches: [branch] }));
    engine.answer('refs.known', () => ({ ...references, remoteBranches: [branch] }));
    engine.answer('push.read_deleted', () => ({
      commit: commitId('b'),
      onlyThere: {
        commits: [{ commit: commitId('b'), subject: 'Close the valve', author: 'Marco Testa' }],
        total: 1,
      },
    }));
    const user = await openRepository(engine);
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
    const user = await openRepository(engine);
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
