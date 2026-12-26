import { useMemo } from 'react';
import type { CommitId } from '../generated/api';
import { useHistoryState, useWorkspaceState } from '../workspace/context';
import { countChanges } from '../workspace/files';
import { type GraphLabel, labelsByCommit } from './labels';

/** Riga delle modifiche locali. */
export interface Changes {
  /** Numero di file, o `null` finché non si sa. */
  readonly count: number | null;
  /** Riga della storia con il commit da cui partono, se è già arrivata. */
  readonly headRow: number | null;
}

/**
 * Presente se la vista mostra il commit da cui partono le modifiche, anche quando non ce ne sono: così
 * le altre righe non si spostano mentre si scopre quante sono.
 */
export function useChangesRow(): Changes | null {
  const count = useWorkspaceState(({ status }) =>
    status?.kind === 'ready' ? countChanges(status.value) : null,
  );
  const isUnborn = useWorkspaceState(
    ({ references }) => references.kind === 'ready' && references.value.head.kind === 'unborn',
  );
  const isNarrowed = useWorkspaceState((state) => state.isOnlyMatches);
  const headRow = useHistoryState((state) => state.headRow);
  const isComplete = useHistoryState((state) => state.isComplete);
  // Durante la lettura il commit può ancora arrivare.
  const isStartShown = headRow !== null || isComplete === false;
  const isShown = isStartShown === true || (isUnborn === true && count !== 0);
  return useMemo(
    () => (isShown === true && isNarrowed === false ? { count, headRow } : null),
    [count, isShown, isNarrowed, headRow],
  );
}

export function useLabels(): ReadonlyMap<CommitId, readonly GraphLabel[]> {
  const references = useWorkspaceState((state) => state.references);
  const hidden = useWorkspaceState((state) => state.hidden);
  const isolated = useWorkspaceState((state) => state.isolated);
  return useMemo(() => {
    if (references.kind !== 'ready') {
      return new Map();
    }
    const isVisible = (reference: string) =>
      isolated === null ? hidden.has(reference) === false : reference === isolated;
    return labelsByCommit(references.value, isVisible);
  }, [references, hidden, isolated]);
}

/** Parole da evidenziare e righe trovate; nessuna riga è attenuata se restano solo i risultati. */
export function useSearchMarks() {
  const text = useWorkspaceState((state) => state.query?.text ?? '');
  const matches = useWorkspaceState((state) => state.matches);
  const isOnlyMatches = useWorkspaceState((state) => state.isOnlyMatches);
  const words = useMemo(() => text.split(/\s+/).filter((word) => word !== ''), [text]);
  const matching = useMemo(
    () => (matches === null || isOnlyMatches === true ? null : new Set(matches)),
    [matches, isOnlyMatches],
  );
  return { words, matching };
}
