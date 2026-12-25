import type { CommitId } from '../generated/api';
import { createLatest } from '../state/latest';
import { viewOf, type WorkspaceParts } from './workspace-state';

/**
 * Tiene allineate alla storia le righe del commit scelto e dei risultati della ricerca.
 *
 * Una riga vale per una certa revisione della storia: quando arriva una revisione più recente va
 * cercata di nuovo. Succede quando i riferimenti cambiano, ma anche alla fine della prima lettura,
 * se l'ordine provvisorio non era quello giusto.
 */
export interface Placement {
  /**
   * Riga di un commit, `null` se la vista non lo mostra. `undefined` se la risposta è superata o
   * non è arrivata.
   */
  readonly locate: (commit: CommitId) => Promise<number | null | undefined>;
  /** Cerca le nuove righe dopo un cambio di vista o di storia. */
  readonly placeAgain: (options: { readonly isRevealed: boolean }) => Promise<void>;
  readonly findMatches: () => Promise<void>;
  /** Fa ignorare la riga di un commit chiesta in precedenza. */
  readonly forgetLocate: () => void;
  readonly close: () => void;
}

export function createPlacement(parts: WorkspaceParts): Placement {
  const { transport, repository, state, history } = parts;
  const places = createLatest();
  const searches = createLatest();
  let isLocating = false;
  let placedRevision = 0;
  let matchedRevision = 0;
  const shownRevision = () => history.state.getState().revision ?? 0;

  async function locate(commit: CommitId): Promise<number | null | undefined> {
    const isCurrent = places.start();
    isLocating = true;
    const input = { repository: repository.id, view: viewOf(state.getState()), commit };
    let row: number | null | undefined;
    do {
      const result = await transport.call('history.locate', input);
      if (isCurrent() === false) {
        return undefined;
      }
      if (result.ok === false) {
        row = undefined;
        break;
      }
      row = result.value.row;
      placedRevision = result.value.revision;
    } while (placedRevision < shownRevision());
    isLocating = false;
    return row;
  }

  async function findMatches(): Promise<void> {
    const isCurrent = searches.start();
    const { query } = state.getState();
    if (query === null) {
      state.setState({ matches: null });
      return;
    }
    const input = { repository: repository.id, view: viewOf(state.getState()), query };
    const result = await transport.call('history.find', input);
    if (isCurrent() === true && result.ok === true) {
      matchedRevision = result.value.revision;
      state.setState({ matches: result.value.rows });
    }
  }

  async function placeSelection(isRevealed: boolean): Promise<void> {
    const { selection } = state.getState();
    if (selection.kind !== 'commit') {
      return;
    }
    const row = await locate(selection.id);
    if (row !== undefined) {
      const { reveals } = state.getState();
      state.setState({
        selection: { ...selection, row },
        reveals: isRevealed === true ? reveals + 1 : reveals,
      });
    }
  }

  const stopFollowing = history.state.subscribe(() => {
    if (placedRevision < shownRevision() && isLocating === false) {
      placedRevision = shownRevision();
      void placeSelection(false);
    }
    if (matchedRevision < shownRevision() && state.getState().matches !== null) {
      matchedRevision = shownRevision();
      void findMatches();
    }
  });

  return {
    locate,
    findMatches,
    placeAgain: async ({ isRevealed }) => {
      await Promise.all([placeSelection(isRevealed), findMatches()]);
    },
    forgetLocate: () => {
      places.start();
      isLocating = false;
    },
    close: () => {
      stopFollowing();
      places.start();
      searches.start();
    },
  };
}
