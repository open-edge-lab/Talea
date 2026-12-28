import { createStore, type StoreApi } from 'zustand/vanilla';
import { type ChangesStore, createChangesStore } from '../changes/changes-store';
import type { Program, Repository, RepositoryChange } from '../generated/api';
import { createHistoryStore, type HistoryStore } from '../history/history-store';
import { settled } from '../state/loadable';
import { isSame } from '../state/use-loaded';
import type { Failure, Result, Transport } from '../transport/transport';
import { countChanges } from './files';
import { EVERYTHING } from './keep-watching';
import { createPlacement } from './placement';
import { createSelectionActions, type SelectionActions } from './selection-actions';
import { createViewActions, type ViewActions } from './view-actions';
import { initialState, type WorkspaceParts, type WorkspaceState } from './workspace-state';

export interface WorkspaceActions extends ViewActions, SelectionActions {
  /** Prima lettura, da avviare una volta sola. */
  readonly start: () => Promise<void>;
  /** Rilegge ciò che può essere cambiato, o tutto. La storia segue da sola i riferimenti. */
  readonly refresh: (change?: RepositoryChange) => Promise<void>;
  /**
   * Permette ai programmi del repository di partire, se sono ancora quelli mostrati all'utente.
   * Restituisce il motivo se non è riuscito.
   */
  readonly trust: (programs: readonly Program[]) => Promise<Failure | null>;
  /** Torna a tenerli spenti. */
  readonly distrust: () => Promise<Failure | null>;
  readonly close: () => void;
}

/** Stato della schermata di un repository aperto. */
export interface WorkspaceStore {
  readonly state: StoreApi<WorkspaceState>;
  readonly history: HistoryStore;
  readonly changes: ChangesStore;
  readonly actions: WorkspaceActions;
}

export function createWorkspaceStore(transport: Transport, repository: Repository): WorkspaceStore {
  const history = createHistoryStore(transport, repository.id);
  const state = createStore<WorkspaceState>(() => initialState(repository));
  const parts: WorkspaceParts = { transport, repository, state, history };
  const placement = createPlacement(parts);
  const view = createViewActions(parts, placement);
  const selection = createSelectionActions(parts, placement, view);
  const changes = createChangesStore({
    ...parts,
    refresh,
    trust,
    showChanges: selection.selectChanges,
  });
  let wanted: RepositoryChange | null = null;
  let refreshing: Promise<void> | null = null;

  /** Una rilettura alla volta: ciò che cambia nel frattempo si legge subito dopo. */
  function refresh(change: RepositoryChange = EVERYTHING): Promise<void> {
    wanted = {
      references: change.references || wanted?.references === true,
      files: change.files || wanted?.files === true,
    };
    refreshing ??= readWanted();
    return refreshing;
  }

  function start(): Promise<void> {
    refreshing = readFirst().then(readWanted);
    return refreshing;
  }

  /**
   * Le righe vengono prima dei file di lavoro: se il motore avviasse tutto insieme, ciò che si guarda per
   * primo arriverebbe più tardi.
   */
  async function readFirst(): Promise<void> {
    await Promise.all([readReferences('refs.known'), history.start()]);
    await readStatus();
    void readRemotes();
    finishReading();
  }

  async function readWanted(): Promise<void> {
    while (wanted !== null) {
      const { references, files } = wanted;
      wanted = null;
      await Promise.all([
        files === true ? readStatus() : null,
        references === true ? readReferences('refs.list') : null,
        references === true ? readRemotes() : null,
      ]);
      finishReading();
    }
    refreshing = null;
  }

  function finishReading(): void {
    state.setState({ refreshes: state.getState().refreshes + 1 });
    void changes.actions.readPast();
    if (state.getState().selection.kind === 'none') {
      selectStart();
    }
  }

  async function readStatus(): Promise<void> {
    if (state.getState().status === null) {
      return;
    }
    const status = settled(await transport.call('repo.status', { repository: repository.id }));
    if (isSame(state.getState().status, status) === false) {
      state.setState({ status });
      if (status.kind === 'ready') {
        selection.followOpenFile(status.value);
      }
    }
  }

  async function readReferences(operation: 'refs.known' | 'refs.list'): Promise<void> {
    const references = settled(await transport.call(operation, { repository: repository.id }));
    const previous = state.getState().references;
    const hasHistoryFailed = history.state.getState().failure !== null;
    if (isSame(previous, references) === true && hasHistoryFailed === false) {
      return;
    }
    state.setState({ references });
    if (references.kind === 'ready') {
      // All'apertura le prime righe sono già state chieste.
      if (previous.kind !== 'loading') {
        await history.reload();
        void placement.placeAgain({ isRevealed: false });
      }
      void readDistances();
    }
  }

  async function readRemotes(): Promise<void> {
    const result = await transport.call('remote.list', { repository: repository.id });
    if (result.ok === false) {
      return;
    }
    const { remotes, sending: sendingTo } = result.value;
    const known = state.getState();
    if (isSame(known.remotes, remotes) === false || known.sendingTo !== sendingTo) {
      state.setState({ remotes, sendingTo });
    }
  }

  async function readDistances(): Promise<void> {
    const result = await transport.call('refs.distances', { repository: repository.id });
    if (result.ok === true) {
      const distances = new Map(result.value.map((distance) => [distance.branch, distance]));
      state.setState({ distances });
    }
  }

  async function changeTrust(change: Promise<Result<null>>): Promise<Failure | null> {
    const result = await change;
    // Anche dopo un rifiuto: se i programmi sono cambiati vanno mostrati di nuovo.
    state.setState({ trustChanges: state.getState().trustChanges + 1 });
    if (result.ok === false) {
      return result.failure;
    }
    await refresh({ references: false, files: true });
    return null;
  }

  function trust(programs: readonly Program[]): Promise<Failure | null> {
    return changeTrust(transport.call('repo.trust', { repository: repository.id, programs }));
  }

  /** All'apertura si parte da ciò su cui si sta lavorando. */
  function selectStart(): void {
    const { status, references } = state.getState();
    // Un'operazione in pausa si conclude da lì, anche se i conflitti risolti non hanno cambiato nulla.
    const isWaiting =
      status?.kind === 'ready' && (status.value.paused !== null || countChanges(status.value) > 0);
    if (isWaiting === true) {
      selection.selectChanges();
    } else if (references.kind === 'ready' && references.value.head.kind !== 'unborn') {
      void selection.goTo(references.value.head.commit);
    }
  }

  return {
    state,
    history,
    changes,
    actions: {
      ...view,
      ...selection,
      start,
      refresh,
      trust,
      distrust: () => changeTrust(transport.call('repo.distrust', { repository: repository.id })),
      close: () => {
        placement.close();
        history.close();
      },
    },
  };
}
