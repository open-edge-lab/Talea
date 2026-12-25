import type { HistoryQuery } from '../generated/api';
import type { Placement } from './placement';
import {
  NO_CRITERIA,
  type SearchCriteria,
  viewOf,
  type WorkspaceParts,
  type WorkspaceState,
} from './workspace-state';

const DAY_SECONDS = 24 * 60 * 60;
/** Attesa prima di cercare, per non farlo a ogni tasto premuto. */
const TYPING_DELAY_MS = 90;

/** Azioni che cambiano quali commit si vedono. */
export interface ViewActions {
  readonly toggleHidden: (branch: string) => void;
  readonly showAllBranches: () => void;
  readonly isolate: (branch: string | null) => void;
  readonly search: (criteria: SearchCriteria) => void;
  readonly clearSearch: () => void;
  readonly setOnlyMatches: (isOnlyMatches: boolean) => void;
}

export function createViewActions(parts: WorkspaceParts, placement: Placement): ViewActions {
  const { state, history } = parts;
  let typing: ReturnType<typeof setTimeout> | undefined;

  function changeView(change: Partial<WorkspaceState>): void {
    state.setState(change);
    history.show(viewOf(state.getState()));
    void placement.placeAgain({ isRevealed: true });
  }

  function applyCriteria(): void {
    const query = queryOf(state.getState().criteria, Date.now() / 1000);
    if (state.getState().isOnlyMatches === true) {
      changeView({ query, matches: null, isOnlyMatches: query !== null });
    } else {
      state.setState({ query, matches: null });
      void placement.findMatches();
    }
  }

  return {
    toggleHidden: (branch) => {
      const hidden = new Set(state.getState().hidden);
      if (hidden.delete(branch) === false) {
        hidden.add(branch);
      }
      changeView({ hidden });
    },
    showAllBranches: () => changeView({ hidden: new Set(), isolated: null }),
    isolate: (isolated) => changeView({ isolated }),
    search: (criteria) => {
      state.setState({ criteria });
      clearTimeout(typing);
      typing = setTimeout(applyCriteria, TYPING_DELAY_MS);
    },
    clearSearch: () => {
      clearTimeout(typing);
      state.setState({ criteria: NO_CRITERIA });
      applyCriteria();
    },
    setOnlyMatches: (isOnlyMatches) => changeView({ isOnlyMatches }),
  };
}

function queryOf({ text, author, days }: SearchCriteria, now: number): HistoryQuery | null {
  const words = text.trim();
  if (words === '' && author === null && days === null) {
    return null;
  }
  const since = days === null ? null : Math.floor(now) - days * DAY_SECONDS;
  return { text: words, author, since };
}
