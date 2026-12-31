import type { CommitId, WorkTreeStatus } from '../generated/api';
import { rowAt } from '../history/history-store';
import { createLatest } from '../state/latest';
import { createContentsReader } from './contents';
import { changedFiles, countChanges, isConflict, isSameFile, type ListedFile } from './files';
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
  /** Porta alle modifiche locali chi non c'è già. A chi ha aperto un conflitto non lo chiude. */
  readonly showConflictList: () => void;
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
  /** Mostra che cosa è cambiato in un file. */
  readonly openFile: (file: ListedFile) => void;
  /** Mostra le due versioni di un file in conflitto, o già risolto, e che cosa ne esce. */
  readonly openConflict: (path: string) => void;
  readonly openFirstFile: () => Promise<void>;
  readonly closeFile: () => void;
  /** Dopo una rilettura il file aperto può essere passato in un altro gruppo, o non esserci più. */
  readonly followOpened: (status: WorkTreeStatus) => void;
}

export function createSelectionActions(
  parts: WorkspaceParts,
  placement: Placement,
  view: ViewActions,
): SelectionActions {
  const { transport, repository, state, history, drafts } = parts;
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
      opened: null,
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
      opened: null,
      request: null,
    });
  }

  function showConflictList(): void {
    const { opened } = state.getState();
    // Un conflitto si vede appena git lo scrive, e l'operazione finisce un attimo dopo.
    if (opened?.kind !== 'conflict') {
      selectChanges();
    }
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
    state.setState({ selection: { kind: 'commit', id, row: null }, opened: null });
    const row = await placement.locate(id);
    if (isCurrent() === true && typeof row === 'number') {
      const { reveals } = state.getState();
      state.setState({ selection: { kind: 'commit', id, row }, reveals: reveals + 1 });
    }
  }

  return {
    selectChanges,
    showConflictList,
    selectStart,
    showHead,
    closeRequest: () => {
      const { selection, request } = state.getState();
      if (request === null) {
        return;
      }
      state.setState({ request: null, opened: null });
      if (selection.kind === 'commit' && selection.row !== null) {
        select(selection.id, selection.row);
      } else {
        selectStart();
      }
    },
    selectRow,
    goTo,
    goToMatch,
    openFile: (file) => state.setState({ opened: { kind: 'difference', file } }),
    openConflict: (path) => state.setState({ opened: { kind: 'conflict', path } }),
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
      const file = files.find((listed) => listed.path === path) ?? files[0];
      if (file !== undefined) {
        const isConflict = file.source.kind === 'conflicted';
        state.setState({
          opened:
            isConflict === true
              ? { kind: 'conflict', path: file.path }
              : { kind: 'difference', file },
        });
      }
    },
    closeFile: () => state.setState({ opened: null }),
    followOpened: (status) => {
      const { opened } = state.getState();
      const composed = opened?.kind === 'conflict' ? opened.path : null;
      // Di un conflitto che non c'è più la bozza non serve, a meno che la si stia guardando: ciò che si è scritto e non
      // salvato sta solo lì, e prima di chiuderla lo si deve poter copiare.
      for (const { path } of drafts.unsaved()) {
        if (path !== composed && isConflict(status, path) === false) {
          drafts.settle(path);
        }
      }
      if (composed !== null) {
        const hasUnsaved = drafts.unsaved().some(({ path }) => path === composed);
        if (isConflict(status, composed) === false && hasUnsaved === false) {
          state.setState({ opened: null });
        }
      } else if (opened?.kind === 'difference' && opened.file.source.kind !== 'commit') {
        const files = changedFiles(status);
        if (files.some((file) => isSameFile(file, opened.file)) === false) {
          const moved = files.find(({ path }) => path === opened.file.path);
          state.setState({
            opened: moved === undefined ? null : { kind: 'difference', file: moved },
          });
        }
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
