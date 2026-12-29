import type { CommitId } from '../generated/api';
import { createLatest } from '../state/latest';
import { LOADING, type Loadable } from '../state/loadable';
import { filesOfCommit } from './files';
import type { CommitContents, WorkspaceParts } from './workspace-state';

/** Tenendo premuta una freccia si passa su molti commit: si legge solo quello in cui ci si ferma. */
const PASSING_MS = 90;
/** Commit già visti di cui si conserva il contenuto: un commit non cambia mai. */
const REMEMBERED = 100;

/** Legge ciò che c'è dentro il commit scelto. */
export function createContentsReader({ transport, repository, state }: WorkspaceParts) {
  const reads = createLatest();
  const remembered = new Map<CommitId, CommitContents>();
  let lastRead = 0;

  function show(commit: CommitId, contents: CommitContents): void {
    remembered.delete(commit);
    remembered.set(commit, contents);
    const [oldest] = remembered.keys();
    if (remembered.size > REMEMBERED && oldest !== undefined) {
      remembered.delete(oldest);
    }
    state.setState({ contents: { kind: 'ready', value: contents } });
  }

  /** Termina quando il contenuto è noto; i conteggi delle righe seguono per conto loro. */
  return async function read(commit: CommitId): Promise<void> {
    const isCurrent = reads.start();
    const known = remembered.get(commit);
    if (known !== undefined) {
      show(commit, known);
      if (known.lineCounts !== null) {
        return;
      }
    } else {
      state.setState({ contents: LOADING });
      const isPassing = performance.now() - lastRead < PASSING_MS;
      lastRead = performance.now();
      if (isPassing === true) {
        await new Promise((done) => setTimeout(done, PASSING_MS));
      }
      if (isCurrent() === false) {
        return;
      }
      const contents = await readContents(commit);
      if (isCurrent() === false) {
        return;
      }
      if (contents.kind !== 'ready') {
        state.setState({ contents });
        return;
      }
      show(commit, contents.value);
    }
    void readLineCounts(commit, isCurrent);
  };

  async function readContents(commit: CommitId): Promise<Loadable<CommitContents>> {
    const input = { repository: repository.id, commit };
    const [details, files] = await Promise.all([
      transport.call('commit.show', input),
      transport.call('commit.files', input),
    ]);
    if (details.ok === false) {
      return { kind: 'failed', failure: details.failure };
    }
    if (files.ok === false) {
      return { kind: 'failed', failure: files.failure };
    }
    const value = {
      details: details.value,
      files: filesOfCommit({ commit, since: null }, files.value),
      lineCounts: null,
    };
    return { kind: 'ready', value };
  }

  /** I conteggi sono un di più: se non arrivano, l'elenco dei file resta comunque utilizzabile. */
  async function readLineCounts(commit: CommitId, isCurrent: () => boolean): Promise<void> {
    const counts = await transport.call('commit.line_counts', {
      repository: repository.id,
      commit,
    });
    const { contents } = state.getState();
    if (isCurrent() === true && counts.ok === true && contents.kind === 'ready') {
      const lineCounts = new Map(counts.value.map((count) => [count.path, count]));
      show(commit, { ...contents.value, lineCounts });
    }
  }
}
