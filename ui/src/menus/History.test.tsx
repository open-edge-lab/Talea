import { createEvent, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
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
    { name: 'other', commit: commitId('b'), upstream: null },
  ],
  remoteBranches: [{ remote: 'origin', name: 'far', commit: commitId('b') }],
  tags: [],
  stashes: [],
  workTrees: [],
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

/** Riga di un branch nel pannello dei riferimenti. */
async function branch(title: string): Promise<HTMLElement> {
  const name = await panel().findByTitle(title);
  return name.closest<HTMLElement>('.reference') as HTMLElement;
}

async function menuOf(title: string) {
  fireEvent.contextMenu(await branch(title));
  return within(await screen.findByRole('menu'));
}

async function menuOfCommit(subject: RegExp) {
  fireEvent.contextMenu(await screen.findByRole('option', { name: subject }));
  return within(await screen.findByRole('menu'));
}

function sent(name: string): unknown {
  return engine.calls.findLast((call) => call.name === name)?.input;
}

/** Trascina un branch su un altro: il browser consegna gli eventi con i dati del trascinamento. */
async function drag(from: string, to: string): Promise<void> {
  const dataTransfer = { setData: () => {}, effectAllowed: 'none' };
  const [source, target] = [await branch(from), await branch(to)];
  fireEvent.dragStart(source, { dataTransfer });
  const over = createEvent.dragOver(target, { dataTransfer });
  fireEvent(target, over);
  if (over.defaultPrevented === true) {
    fireEvent.drop(target, { dataTransfer });
  }
  fireEvent.dragEnd(source, { dataTransfer });
}

const topic = { kind: 'local', name: 'topic' };
const item = (name: RegExp) => ({ name }) as const;

describe('Actions on the history', () => {
  it('offer only what would change something', async () => {
    const user = await open();
    const asked = (menu: Awaited<ReturnType<typeof menuOf>>) =>
      menu
        .getAllByRole('menuitem')
        .map(({ textContent }) => textContent)
        .filter((text) => /merge|rebase|fast-forward/.test(text));
    engine.answer('refs.relation', () => ({ ahead: 2, behind: 0 }));
    expect(asked(await menuOf('topic'))).toEqual([]);
    await user.keyboard('{Escape}');
    engine.answer('refs.relation', () => ({ ahead: 0, behind: 3 }));
    expect(asked(await menuOf('topic'))).toEqual([
      'Porta main dove si trova topicfast-forward',
      'Unisci topic in mainmerge',
    ]);
    await user.keyboard('{Escape}');
    engine.answer('refs.relation', () => ({ ahead: 1, behind: 1 }));
    expect(asked(await menuOf('origin/far'))).toEqual([
      'Unisci origin/far in mainmerge',
      'Fai partire main da origin/farrebase',
    ]);
  });

  it('merge a branch, and show the conflicts', async () => {
    const user = await open();
    engine.answer('merge.start', () => ({ kind: 'blocked', files: ['a.txt'] }));
    await user.click((await menuOf('topic')).getByRole('menuitem', item(/^Unisci topic/)));
    let finish = () => {};
    const working = new Promise<void>((resolve) => {
      finish = resolve;
    });
    engine.answer('merge.start', async () => {
      await working;
      return { kind: 'conflicts' };
    });
    await user.click(await screen.findByRole('button', { name: 'Mettile da parte e procedi' }));
    expect(sent('merge.start')).toMatchObject({ branch: topic, localChanges: 'put_aside' });
    // La domanda si chiude subito, e se ci vuole tempo lo dice un avviso.
    expect(screen.queryByRole('dialog')).toBeNull();
    await screen.findByText('In corso…');
    finish();
    await screen.findByText('Alcuni file hanno due versioni: scegli quale tenere.');
    const row = await screen.findByRole('option', { name: /modific/i });
    expect(row.getAttribute('aria-selected')).toBe('true');
  });

  it('warn before rewriting commits that others may have', async () => {
    const user = await open();
    engine.answer('history.published', () => 2);
    await user.click((await menuOf('topic')).getByRole('menuitem', item(/^Fai partire main/)));
    const question = await screen.findByRole('dialog', {
      name: 'Riscrivere commit già inviati?',
    });
    expect(question.textContent).toContain('2 commit sono già in un remoto');
    expect(sent('history.published')).toMatchObject({ since: { kind: 'branch', branch: topic } });
    expect(sent('rebase.start')).toBeUndefined();
    await user.click(within(question).getByRole('button', { name: 'Procedi comunque' }));
    await waitFor(() => expect(sent('rebase.start')).toMatchObject({ onto: topic }));
  });

  it('copy, oppose and go back to a commit', async () => {
    const user = await open();
    const commit = commitId('b');
    const choose = async (name: RegExp) => {
      await user.click((await menuOfCommit(/First commit/)).getByRole('menuitem', item(name)));
    };
    await choose(/^Copia su main/);
    expect(sent('commit.cherry_pick')).toMatchObject({ commit, localChanges: 'keep' });
    await choose(/^Crea il commit contrario/);
    expect(sent('commit.revert')).toMatchObject({ commit });
    await choose(/tieni le modifiche/);
    await waitFor(() => expect(sent('branch.reset')).toMatchObject({ commit }));
    await choose(/scarta tutto/);
    const question = await screen.findByRole('dialog', {
      name: 'Riportare main a bbbbbbb e scartare tutto?',
    });
    expect(sent('branch.reset_hard')).toBeUndefined();
    engine.answer('branch.reset_hard', () => ({ keptInTrash: ['work.ipynb'] }));
    await user.click(within(question).getByRole('button', { name: 'Scarta tutto' }));
    expect(sent('branch.reset_hard')).toMatchObject({ commit });
    await screen.findByText(/Nel cestino trovi la versione di prima di work\.ipynb/);
    // Il commit su cui si è già non si copia e non ci si torna.
    const current = await menuOfCommit(/Second commit/);
    expect(current.queryByRole('menuitem', item(/^Copia/))).toBeNull();
    expect(current.queryByRole('menuitem', item(/scarta tutto/))).toBeNull();
  });

  it('ask who the author is, then go on', async () => {
    const user = await open();
    engine.refuse('commit.revert', 'identity_unknown');
    engine.answer('identity.save', () => {
      engine.answer('commit.revert', () => DONE);
      return null;
    });
    const menu = await menuOfCommit(/First commit/);
    await user.click(menu.getByRole('menuitem', item(/contrario/)));
    await user.type(await screen.findByLabelText('Nome'), 'Ada');
    await user.type(screen.getByLabelText('Email'), 'ada@example.com{Enter}');
    await screen.findByText('Creato un commit che toglie quelle modifiche');
  });

  it('start by dropping a branch on the current one, or the other way round', async () => {
    const user = await open();
    await drag('topic', 'main');
    const menu = within(await screen.findByRole('menu', { name: 'topic → main' }));
    await user.click(menu.getByRole('menuitem', item(/^Unisci topic in main/)));
    expect(sent('merge.start')).toMatchObject({ branch: topic });
    await drag('main', 'topic');
    const back = within(await screen.findByRole('menu', { name: 'main → topic' }));
    await user.click(back.getByRole('menuitem', item(/^Fai partire main da topic/)));
    await waitFor(() => expect(sent('rebase.start')).toMatchObject({ onto: topic }));
    await drag('topic', 'other');
    await screen.findByText('Trascina un branch da o verso quello su cui lavori');
    await drag('topic', 'topic');
    expect(screen.queryByRole('menu')).toBeNull();
  });

  it('are not offered while something is paused', async () => {
    engine.answer('repo.status', () => ({
      ...cleanStatus,
      paused: { kind: 'merge', from: 'topic', commit: commitId('b') },
    }));
    const user = await open();
    await screen.findAllByText('Unione in pausa.');
    const menu = await menuOf('topic');
    expect(menu.queryByRole('menuitem', item(/^(Passa|Unisci|Fai partire)/))).toBeNull();
    await user.keyboard('{Escape}');
    const commit = await menuOfCommit(/First commit/);
    expect(commit.getAllByRole('menuitem')).toHaveLength(2);
    await user.click(commit.getByRole('menuitem', item(/^Crea un branch/)));
    await screen.findByLabelText('Nome');
    expect(screen.queryByLabelText('Passa subito al nuovo branch')).toBeNull();
  });
});
