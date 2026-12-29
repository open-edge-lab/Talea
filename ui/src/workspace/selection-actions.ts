import type { CommitId, WorkTreeStatus } from '../generated/api';
import { rowAt } from '../history/history-store';
import { createLatest } from '../state/latest';
import { createContentsReader } from './contents';
import { changedFiles, countChanges, isSameFile, type ListedFile } from './files';
import type { Placement } from './placement';
import type { ViewActions } from './view-actions';
import {
  type Selection,
  viewOf,
  type WorkspaceParts,
  type WorkspaceState,
} from './workspace-state';

/** Azioni su ciò che è scelto: un commit, le modifiche locali, un file. */
export interface SelectionActions {
  readonly selectChanges: () => void;
  readonly selectRow: (row: number) => Promise<void>;
  /** Un commit cercato di proposito torna visibile anche se i filtri lo escludevano. */
  readonly goTo: (commit: CommitId) => Promise<void>;
  /** Ciò su cui si sta lavorando: le modifiche locali, o l'ultimo commit. */
  readonly selectStart: () => void;
  /** Porta il grafo all'ultimo commit di una richiesta, se lo mostra. I filtri restano come sono. */
  readonly showHead: (commit: CommitId) => Promise<void>;
  /** Torna dalla richiesta a ciò che è scelto nel grafo. */
  readonly closeRequest: () => void;
  /** Passa al risultato della ricerca successivo o precedente. */
  readonly goToMatch: (direction: 1 | -1) => Promise<void>;
  readonly openFile: (file: ListedFile) => void;
  readonly openFirstFile: () => Promise<void>;
  readonly closeFile: () => void;
  /** Dopo una rilettura il file aperto può essere passato in un altro gruppo, o non esserci più. */
  readonly followOpenFile: (status: WorkTreeStatus) => void;
}

export function createSelectionActions(
  parts: WorkspaceParts,
  placement: Placement,
  view: ViewActions,
): SelectionActions {
  const { transport, repository, state, history } = parts;
  const readContents = createContentsReader(parts);
  const selections = createLatest();
  let reading: Promise<void> = Promise.resolve();

  /** Sceglie un commit che sta nella riga indicata e la porta in vista. */
  function select(id: CommitId, row: number | null): void {
    selections.start();
    const { reveals } = state.getState();
    state.setState({
      selection: { kind: 'commit', id, row },
      reveals: reveals + 1,
      openFile: null,
      request: null,
    });
    reading = readContents(id);
  }

  async function goTo(commit: CommitId): Promise<void> {
    select(commit, null);
    let row = await placement.locate(commit);
    const { hidden, isolated, isOnlyMatches } = state.getState();
    if (row === null && (hidden.size > 0 || isolated !== null || isOnlyMatches === true)) {
      view.showAllBranches();
      if (isOnlyMatches === true) {
        view.setOnlyMatches(false);
      }
      row = await placement.locate(commit);
    }
    if (row !== undefined) {
      const { reveals } = state.getState();
      state.setState({ selection: { kind: 'commit', id: commit, row }, reveals: reveals + 1 });
    }
  }

  async function selectRow(row: number): Promise<void> {
    placement.forgetLocate();
    const known = rowAt(history.state.getState(), row);
    if (known !== null) {
      select(known.id, row);
      return;
    }
    // Un salto lontano arriva dove le righe non sono ancora state chieste.
    const isCurrent = selections.start();
    const input = {
      repository: repository.id,
      view: viewOf(state.getState()),
      from: row,
      count: 1,
    };
    const result = await transport.call('history.rows', input);
    const [found] = result.ok === true ? result.value.rows : [];
    if (found !== undefined && isCurrent() === true) {
      select(found.id, row);
    }
  }

  async function goToMatch(direction: 1 | -1): Promise<void> {
    const { matches, selection } = state.getState();
    const from = selection.kind === 'commit' ? (selection.row ?? -1) : -1;
    const next =
      direction === 1 ? matches?.find((row) => row > from) : matches?.findLast((row) => row < from);
    if (next !== undefined) {
      await selectRow(next);
    }
  }

  function selectChanges(): void {
    selections.start();
    placement.forgetLocate();
    const { reveals } = state.getState();
    state.setState({
      selection: { kind: 'changes' },
      reveals: reveals + 1,
      openFile: null,
      request: null,
    });
  }

  function selectStart(): void {
    const { status, references } = state.getState();
    // Un'operazione in pausa si conclude da lì, anche se i conflitti risolti non hanno cambiato nulla.
    const isWaiting =
      status?.kind === 'ready' && (status.value.paused !== null || countChanges(status.value) > 0);
    if (isWaiting === true) {
      selectChanges();
    } else if (references.kind === 'ready' && references.value.head.kind !== 'unborn') {
      void goTo(references.value.head.commit);
    }
  }

  async function showHead(id: CommitId): Promise<void> {
    const isCurrent = selections.start();
    state.setState({ selection: { kind: 'commit', id, row: null }, openFile: null });
    const row = await placement.locate(id);
    if (isCurrent() === true && typeof row === 'number') {
      const { reveals } = state.getState();
      state.setState({ selection: { kind: 'commit', id, row }, reveals: reveals + 1 });
    }
  }

  return {
    selectChanges,
    selectStart,
    showHead,
    closeRequest: () => {
      const { selection, request } = state.getState();
      if (request === null) {
        return;
      }
      state.setState({ request: null, openFile: null });
      if (selection.kind === 'commit' && selection.row !== null) {
        select(selection.id, selection.row);
      } else {
        selectStart();
      }
    },
    selectRow,
    goTo,
    goToMatch,
    openFile: (openFile) => state.setState({ openFile }),
    openFirstFile: async () => {
      // Chi preme Invio subito dopo una freccia arriva prima dei file: si aspettano.
      const { selection } = state.getState();
      await reading;
      if (isSameSubject(state.getState().selection, selection) === false) {
        return;
      }
      const files = shownFiles(state.getState());
      // Guardando la storia di un file, il primo da aprire è quello.
      const { path } = state.getState().criteria;
      const openFile = files.find((file) => file.path === path) ?? files[0];
      if (openFile !== undefined) {
        state.setState({ openFile });
      }
    },
    closeFile: () => state.setState({ openFile: null }),
    followOpenFile: (status) => {
      const { openFile } = state.getState();
      if (openFile === null || openFile.source.kind === 'commit') {
        return;
      }
      const files = changedFiles(status);
      if (files.some((file) => isSameFile(file, openFile)) === false) {
        state.setState({ openFile: files.find(({ path }) => path === openFile.path) ?? null });
      }
    },
  };
}

function isSameSubject(one: Selection, other: Selection): boolean {
  return one.kind === 'commit' && other.kind === 'commit'
    ? one.id === other.id
    : one.kind === other.kind;
}

/** File elencati nel pannello di dettaglio, dall'alto. */
export function shownFiles(state: WorkspaceState): readonly ListedFile[] {
  const { selection, status, contents, request } = state;
  if (request !== null) {
    return request.files.kind === 'ready' ? request.files.value.list : [];
  }
  if (selection.kind === 'changes' && status?.kind === 'ready') {
    return changedFiles(status.value);
  }
  return selection.kind === 'commit' && contents.kind === 'ready' ? contents.value.files : [];
}
