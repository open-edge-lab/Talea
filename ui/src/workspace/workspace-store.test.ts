import { describe, expect, it, vi } from 'vitest';
import type { Repository } from '../generated/api';
import { rowAt } from '../history/history-store';
import { startEngine } from '../test-engine';
import { cleanStatus, commitId, workTree } from '../test-samples';
import { NO_CRITERIA } from './workspace-state';
import { createWorkspaceStore } from './workspace-store';

async function openWorkspace(repository: Repository = workTree('/work/talea')) {
  const engine = startEngine();
  const store = createWorkspaceStore(engine.transport, repository);
  const countOf = (name: string) => engine.calls.filter((call) => call.name === name).length;
  return { engine, countOf, state: store.state, history: store.history, ...store.actions };
}

describe('workspace', () => {
  it('starts from the commit being worked on', async () => {
    const workspace = await openWorkspace();
    await workspace.refresh();
    await vi.waitFor(() =>
      expect(workspace.state.getState()).toMatchObject({
        selection: { kind: 'commit', id: commitId('a'), row: 0 },
        contents: { kind: 'ready', value: { details: { subject: 'Second commit' } } },
      }),
    );
  });

  it('asks for the files only after the first rows', async () => {
    const workspace = await openWorkspace();
    await workspace.start();
    const names = workspace.engine.calls.map(({ name }) => name);
    expect(names.slice(0, 2)).toEqual(['refs.known', 'history.rows']);
    expect(names).toContain('repo.status');
    expect(names).not.toContain('refs.list');
    expect(rowAt(workspace.history.state.getState(), 0)?.subject).toBe('Second commit');
    expect(workspace.state.getState().selection).toMatchObject({ id: commitId('a') });
  });

  it('starts from the local changes when there are some', async () => {
    const workspace = await openWorkspace();
    workspace.engine.answer('repo.status', () => ({ ...cleanStatus, untracked: ['new.txt'] }));
    await workspace.refresh();
    expect(workspace.state.getState().selection).toEqual({ kind: 'changes' });
    await workspace.openFirstFile();
    expect(workspace.state.getState().opened).toMatchObject({ file: { path: 'new.txt' } });
  });

  it('does not ask for the files of a bare repository', async () => {
    const layout = { kind: 'bare', gitDir: '/work/copy.git' } as const;
    const workspace = await openWorkspace({ id: '/work/copy.git', name: 'copy.git', layout });
    await workspace.refresh();
    expect(workspace.state.getState().status).toBeNull();
    expect(workspace.countOf('repo.status')).toBe(0);
  });

  it('reads the history again only when references change', async () => {
    const workspace = await openWorkspace();
    workspace.history.need(0, 10);
    await workspace.refresh();
    await workspace.refresh();
    expect(workspace.countOf('history.rows')).toBe(1);

    workspace.engine.answer('refs.list', () => ({
      head: { kind: 'detached', commit: commitId('b') },
      branches: [],
      remoteBranches: [],
      tags: [],
      stashes: [],
      workTrees: [],
    }));
    await workspace.refresh();
    expect(workspace.countOf('history.rows')).toBe(2);
  });

  it('recovers when a reading that failed works again', async () => {
    const workspace = await openWorkspace();
    workspace.engine.answer('history.rows', () => Promise.reject(new Error('unreachable')));
    workspace.history.need(0, 10);
    await workspace.refresh();
    await vi.waitFor(() => expect(workspace.history.state.getState().failure).not.toBeNull());

    workspace.engine.answer('history.rows', () => ({
      revision: 1,
      rowCount: 0,
      isComplete: true,
      laneCount: 1,
      headRow: null,
      rows: [],
    }));
    await workspace.refresh();
    await vi.waitFor(() => expect(workspace.history.state.getState().failure).toBeNull());
  });

  it('reads only what changed, one reading at a time', async () => {
    const workspace = await openWorkspace();
    await workspace.refresh();
    await workspace.refresh({ references: false, files: true });
    expect(workspace.countOf('refs.list')).toBe(1);
    expect(workspace.countOf('repo.status')).toBe(2);

    // Ciò che cambia durante una lettura si legge dopo, tutto insieme.
    const changes = [1, 2, 3].map(() => workspace.refresh({ references: false, files: true }));
    void workspace.refresh({ references: true, files: false });
    await Promise.all(changes);
    expect(workspace.countOf('repo.status')).toBe(4);
    expect(workspace.countOf('refs.list')).toBe(2);
  });

  it('follows an open file to the group it moves to, and closes it when it is gone', async () => {
    const workspace = await openWorkspace();
    const change = { path: 'a.txt', change: { kind: 'modified' } } as const;
    workspace.engine.answer('repo.status', () => ({ ...cleanStatus, unstaged: [change] }));
    await workspace.refresh();
    await workspace.openFirstFile();

    workspace.engine.answer('repo.status', () => ({ ...cleanStatus, staged: [change] }));
    await workspace.refresh();
    expect(workspace.state.getState().opened).toMatchObject({
      file: { source: { kind: 'staged' } },
    });
    workspace.engine.answer('repo.status', () => cleanStatus);
    await workspace.refresh();
    expect(workspace.state.getState().opened).toBeNull();
  });

  it('shows everything again to reach a commit that is hidden', async () => {
    const workspace = await openWorkspace();
    await workspace.refresh();
    workspace.isolate('refs/heads/feature/one');
    workspace.engine.answer('history.locate', ({ view }) => ({
      revision: 1,
      row: view?.isolated === null ? 0 : null,
    }));
    await workspace.goTo(commitId('a'));
    expect(workspace.state.getState()).toMatchObject({
      isolated: null,
      selection: { id: commitId('a'), row: 0 },
    });
  });

  it('finds the selected commit again when the order of the history is corrected', async () => {
    const workspace = await openWorkspace();
    workspace.history.need(0, 10);
    await workspace.refresh();
    await vi.waitFor(() => expect(workspace.state.getState().selection).toMatchObject({ row: 0 }));
    const { reveals } = workspace.state.getState();

    workspace.engine.answer('history.locate', () => ({ revision: 2, row: 1 }));
    workspace.engine.answer('history.rows', () => ({
      revision: 2,
      rowCount: 0,
      isComplete: true,
      laneCount: 1,
      headRow: 1,
      rows: [],
    }));
    void workspace.history.reload();
    await vi.waitFor(() => expect(workspace.state.getState().selection).toMatchObject({ row: 1 }));
    expect(workspace.state.getState().reveals).toBe(reveals);
  });

  it('moves between the results of a search', async () => {
    const workspace = await openWorkspace();
    await workspace.refresh();
    workspace.search({ ...NO_CRITERIA, text: 'commit' });
    await vi.waitFor(() => expect(workspace.state.getState().matches).toEqual([0, 1]));
    workspace.history.need(0, 10);
    await workspace.goToMatch(1);
    expect(workspace.state.getState().selection).toMatchObject({ row: 1 });
    await workspace.goToMatch(-1);
    expect(workspace.state.getState().selection).toMatchObject({ row: 0 });

    workspace.setOnlyMatches(true);
    workspace.clearSearch();
    expect(workspace.state.getState()).toMatchObject({ query: null, isOnlyMatches: false });
  });

  it('shows only the commits that changed a file and opens that file', async () => {
    const workspace = await openWorkspace();
    await workspace.refresh();
    workspace.engine.answer('commit.files', () => [
      { path: 'a.txt', change: { kind: 'modified' } },
      { path: 'src/main.rs', change: { kind: 'modified' } },
    ]);
    workspace.showFileHistory('src/main.rs');
    const { input } = workspace.engine.calls.findLast(({ name }) => name === 'history.rows') ?? {};
    expect(input).toMatchObject({ view: { only: { path: 'src/main.rs', text: '' } } });

    await workspace.goTo(commitId('b'));
    await workspace.openFirstFile();
    expect(workspace.state.getState().opened).toMatchObject({ file: { path: 'src/main.rs' } });
  });

  it('reads only the commit it stops on while passing over many', async () => {
    const workspace = await openWorkspace();
    await workspace.goTo(commitId('a'));
    for (const digit of ['b', 'c', 'd', 'e']) {
      void workspace.goTo(commitId(digit));
    }
    await vi.waitFor(() =>
      expect(workspace.state.getState().contents).toMatchObject({
        value: { details: { id: commitId('e') } },
      }),
    );
    expect(workspace.countOf('commit.show')).toBe(2);
    await workspace.goTo(commitId('a'));
    expect(workspace.state.getState().contents.kind).toBe('ready');
    expect(workspace.countOf('commit.show')).toBe(2);
  });
});
