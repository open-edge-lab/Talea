import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { References } from '../generated/api';
import { LanguageProvider } from '../i18n/language';
import { DONE, startEngine, type TestEngine } from '../test-engine';
import { cleanStatus, commitId } from '../test-samples';
import { Workspace } from '../workspace/Workspace';

const references: References = {
  head: { kind: 'branch', name: 'main', commit: commitId('a') },
  branches: [
    { name: 'main', commit: commitId('a'), upstream: null },
    { name: 'topic', commit: commitId('b'), upstream: null },
  ],
  remoteBranches: [{ remote: 'origin', name: 'far', commit: commitId('b') }],
  tags: [{ name: 'v1', commit: commitId('b') }],
  stashes: [{ commit: commitId('d'), base: commitId('a'), message: 'On main: mine', createdAt: 0 }],
  workTrees: [
    { path: '/work/talea', branch: 'main', commit: commitId('a'), isCurrent: true },
    { path: '/work/other', branch: 'topic', commit: commitId('b'), isCurrent: false },
  ],
};

let engine: TestEngine;
beforeEach(() => {
  engine = startEngine();
  engine.answer('refs.known', () => references);
  engine.answer('refs.list', () => references);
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

const panel = () => within(screen.getByRole('navigation', { name: 'Riferimenti' }));

/** Apre il menu di una voce del pannello dei riferimenti. */
async function menuOf(title: string) {
  fireEvent.contextMenu(await panel().findByTitle(title));
  return within(await screen.findByRole('menu'));
}

function sent(name: string): unknown {
  return engine.calls.findLast((call) => call.name === name)?.input;
}

describe('Menus', () => {
  it('switches branch, and puts aside the changes in the way', async () => {
    const user = await open();
    engine.answer('branch.switch', ({ localChanges }) =>
      localChanges === 'keep'
        ? { kind: 'blocked', files: ['a.txt'] }
        : { ...DONE, isWorkStashed: true },
    );
    const menu = await menuOf('topic');
    await user.click(menu.getByRole('menuitem', { name: /^Passa a topic/ }));
    expect(screen.queryByRole('menu')).toBeNull();
    const question = await screen.findByRole('dialog', {
      name: 'Le modifiche locali sono d’intralcio',
    });
    expect(question.textContent).toContain('a.txt');
    await user.click(within(question).getByRole('button', { name: 'Mettile da parte e procedi' }));
    expect(sent('branch.switch')).toMatchObject({ name: 'topic', localChanges: 'put_aside' });
    await screen.findByText(/^Ora sei su topic\. Le modifiche locali non potevano tornare/);
  });

  it('says when a version that git does not record went to the trash', async () => {
    const user = await open();
    const keptInTrash = ['analysis.ipynb'];
    engine.answer('branch.switch', () => ({ ...DONE, keptInTrash }));
    await user.dblClick(await panel().findByTitle('topic'));
    await screen.findByText(
      /^Ora sei su topic\. Nel cestino trovi la versione di prima di analysis\.ipynb/,
    );
    engine.answer('stash.push', () => ({ keptInTrash }));
    engine.answer('repo.status', () => ({ ...cleanStatus, untracked: ['a.txt'] }));
    await user.click(screen.getByRole('button', { name: 'Aggiorna' }));
    const stash = screen.getByRole('button', { name: 'Stash' });
    await waitFor(() => expect(stash).toHaveProperty('disabled', false));
    await user.click(stash);
    await screen.findByText(/da parte.*Nel cestino trovi/);
  });

  it('switches with a double click, creating the branch of a remote', async () => {
    const user = await open();
    await user.dblClick(await panel().findByTitle('topic'));
    expect(sent('branch.switch')).toMatchObject({ name: 'topic' });
    await user.dblClick(panel().getByTitle('origin/far'));
    expect(sent('branch.track')).toMatchObject({ remote: 'origin', name: 'far' });
    await user.dblClick(panel().getByTitle('main'));
    expect(engine.calls.filter(({ name }) => name === 'branch.switch')).toHaveLength(1);
  });

  it('creates a branch only with a name git accepts', async () => {
    const user = await open();
    await user.click(screen.getByRole('button', { name: 'Branch' }));
    const question = await screen.findByRole('dialog', { name: 'Nuovo branch' });
    await within(question).findByText('Parte da aaaaaaa, Second commit');
    const name = within(question).getByLabelText(/^Nome/);
    const create = within(question).getByRole('button', { name: 'Crea il branch' });
    for (const [text, problem] of [
      ['topic', /Esiste già/],
      ['a..b', /Git non ammette/],
    ] as const) {
      await user.clear(name);
      await user.type(name, text);
      expect(within(question).getByText(problem)).toBeDefined();
      await user.click(create);
      expect(sent('branch.create')).toBeUndefined();
    }
    await user.clear(name);
    await user.type(name, 'my branch{Enter}');
    expect(sent('branch.create')).toMatchObject({
      name: 'my-branch',
      start: commitId('a'),
      switch: 'keep',
    });
    await screen.findByText('Branch my-branch creato');
  });

  it('keeps the question open when the engine refuses', async () => {
    const user = await open();
    engine.refuse('tag.create', 'name_taken');
    fireEvent.contextMenu(await screen.findByRole('option', { name: /First commit/ }));
    await user.click(await screen.findByRole('menuitem', { name: 'Crea un tag…' }));
    const question = await screen.findByRole('dialog', { name: 'Nuovo tag' });
    await user.type(within(question).getByLabelText(/^Nome/), 'v2{Enter}');
    expect((await within(question).findByRole('alert')).textContent).toContain('esiste già');
    expect(sent('tag.create')).toMatchObject({ commit: commitId('b'), message: null });
  });

  it('reports a refusal even when another question took the place of the first', async () => {
    const user = await open();
    engine.refuse('branch.create', 'programs_not_trusted');
    engine.answer('repo.trust', () => {
      engine.refuse('branch.create', 'name_taken');
      return null;
    });
    await user.click(await screen.findByRole('button', { name: 'Branch' }));
    await user.click(await screen.findByLabelText('Passa subito al nuovo branch'));
    await user.type(await screen.findByLabelText('Nome'), 'feature/two{Enter}');
    await user.click(await screen.findByRole('button', { name: 'Mi fido, procedi' }));
    expect((await screen.findByRole('alert')).textContent).toContain('nome');
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('deletes a branch only after telling which commits would be lost', async () => {
    const user = await open();
    engine.answer('branch.delete', () => ({ kind: 'unmerged', commits: 3 }));
    await user.click((await menuOf('topic')).getByRole('menuitem', { name: 'Elimina' }));
    const question = await screen.findByRole('dialog', { name: 'Eliminare topic?' });
    expect(question.textContent).toContain('3 commit che non sono in nessun altro branch');
    expect(sent('branch.delete_unmerged')).toBeUndefined();
    await user.click(within(question).getByRole('button', { name: 'Elimina il branch' }));
    expect(sent('branch.delete_unmerged')).toMatchObject({ name: 'topic' });
    // Il branch corrente non si può eliminare né raggiungere.
    const current = await menuOf('main');
    expect(current.queryByRole('menuitem', { name: 'Elimina' })).toBeNull();
    expect(current.queryByRole('menuitem', { name: /^Passa/ })).toBeNull();
  });

  it('takes a stash back or deletes it', async () => {
    const user = await open();
    const title = 'stash@{0} On main: mine';
    await user.click((await menuOf(title)).getByRole('menuitem', { name: /^Riprendi/ }));
    expect(sent('stash.pop')).toMatchObject({ stash: commitId('d') });
    await screen.findByText('Modifiche riprese');
    // Una versione che era in stage può non trovare più posto: allora lo stash non sparisce.
    engine.answer('stash.pop', () => ({ ...DONE, isWorkStashed: true }));
    await user.click((await menuOf(title)).getByRole('menuitem', { name: /^Riprendi/ }));
    await screen.findByText(/^Modifiche riprese\. .*è ancora nello stash\.$/);
    await user.click((await menuOf(title)).getByRole('menuitem', { name: 'Elimina lo stash…' }));
    await user.click(await screen.findByRole('button', { name: 'Eliminale' }));
    expect(sent('stash.drop')).toMatchObject({ stash: commitId('d') });
  });

  it('opens a branch in another folder', async () => {
    const user = await open();
    const menu = await menuOf('topic');
    await user.click(menu.getByRole('menuitem', { name: /^Apri in un’altra cartella/ }));
    const question = await screen.findByRole('dialog', {
      name: 'Apri topic in un’altra cartella',
    });
    const folder = within(question).getByLabelText<HTMLInputElement>('Cartella da creare');
    expect(folder.value).toBe('/work/talea-topic');
    await user.click(within(question).getByRole('button', { name: 'Crea e apri' }));
    expect(sent('worktree.add')).toMatchObject({
      folder: '/work/talea-topic',
      branch: { kind: 'local', name: 'topic' },
    });
    await waitFor(() => expect(sent('repo.open')).toEqual({ path: '/work/talea-topic' }));
  });

  it('can be used with the keyboard', async () => {
    const user = await open();
    const menu = await menuOf('topic');
    const [first, second] = menu.getAllByRole('menuitem');
    expect(document.activeElement).toBe(first);
    await user.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(second);
    await user.keyboard('{ArrowUp}{ArrowUp}');
    expect(document.activeElement).toBe(menu.getAllByRole('menuitem').at(-1));
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('menu')).toBeNull();
  });
});
