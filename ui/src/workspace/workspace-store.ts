import { createStore, type StoreApi } from 'zustand/vanilla';
import type { Repository, RepositoryChange } from '../generated/api';
import { createHistoryStore, type HistoryStore } from '../history/history-store';
import { settled } from '../state/loadable';
import { isSame } from '../state/use-loaded';
import type { Failure, Transport } from '../transport/transport';
import { countChanges } from './files';
import { EVERYTHING } from './keep-watching';
import { createPlacement } from './placement';
import { createSelectionActions, type SelectionActions } from './selection-actions';
import { createViewActions, type ViewActions } from './view-actions';
import { initialState, type WorkspaceParts, type WorkspaceState } from './workspace-state';

export interface WorkspaceActions extends ViewActions, SelectionActions {
  /** Rilegge ciò che può essere cambiato, o tutto. La storia segue da sola i riferimenti. */
  readonly refresh: (change?: RepositoryChange) => Promise<void>;
  /**
   * Dà o toglie fiducia al repository, cioè accende o spegne i suoi filtri. Restituisce il motivo se
   * non è riuscito.
   */
  readonly setTrusted: (isTrusted: boolean) => Promise<Failure | null>;
  readonly close: () => void;
}

/** Stato della schermata di un repository aperto. */
export interface WorkspaceStore {
  readonly state: StoreApi<WorkspaceState>;
  readonly history: HistoryStore;
  readonly actions: WorkspaceActions;
}

export function createWorkspaceStore(transport: Transport, repository: Repository): WorkspaceStore {
  const history = createHistoryStore(transport, repository.id);
  const state = createStore<WorkspaceState>(() => initialState(repository));
  const parts: WorkspaceParts = { transport, repository, state, history };
  const placement = createPlacement(parts);
  const view = createViewActions(parts, placement);
  const selection = createSelectionActions(parts, placement, view);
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

  async function readWanted(): Promise<void> {
    while (wanted !== null) {
      const { references, files } = wanted;
      wanted = null;
      await Promise.all([
        files === true ? readStatus() : null,
        references === true ? readReferences() : null,
      ]);
      state.setState({ refreshes: state.getState().refreshes + 1 });
      if (state.getState().selection.kind === 'none') {
        selectStart();
      }
    }
    refreshing = null;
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

  async function readReferences(): Promise<void> {
    const references = settled(await transport.call('refs.list', { repository: repository.id }));
    const previous = state.getState().references;
    const hasHistoryFailed = history.state.getState().failure !== null;
    if (isSame(previous, references) === true && hasHistoryFailed === false) {
      return;
    }
    state.setState({ references });
    if (references.kind === 'ready') {
      // La prima lettura della storia la chiede il grafo, quando sa quante righe mostra.
      if (previous.kind !== 'loading') {
        await history.reload();
        void placement.placeAgain({ isRevealed: false });
      }
      void readDistances();
    }
  }

  async function readDistances(): Promise<void> {
    const result = await transport.call('refs.distances', { repository: repository.id });
    if (result.ok === true) {
      const distances = new Map(result.value.map((distance) => [distance.branch, distance]));
      state.setState({ distances });
    }
  }

  async function setTrusted(isTrusted: boolean): Promise<Failure | null> {
    const operation = isTrusted === true ? 'repo.trust' : 'repo.distrust';
    const result = await transport.call(operation, { repository: repository.id });
    if (result.ok === false) {
      return result.failure;
    }
    state.setState({ trustChanges: state.getState().trustChanges + 1 });
    await refresh({ references: false, files: true });
    return null;
  }

  /** All'apertura si parte da ciò su cui si sta lavorando. */
  function selectStart(): void {
    const { status, references } = state.getState();
    if (status?.kind === 'ready' && countChanges(status.value) > 0) {
      selection.selectChanges();
    } else if (references.kind === 'ready' && references.value.head.kind !== 'unborn') {
      void selection.goTo(references.value.head.commit);
    }
  }

  return {
    state,
    history,
    actions: {
      ...view,
      ...selection,
      refresh,
      setTrusted,
      close: () => {
        placement.close();
        history.close();
      },
    },
  };
}
