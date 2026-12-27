import { useMemo } from 'react';
import type { ConflictKind, ConflictSide, Resolution, WorkTreeStatus } from '../generated/api';
import { useMessages } from '../i18n/language';
import { useWorkspaceState } from '../workspace/context';
import { type Sides, sidesOf } from './sides';

/** Come chiamare le due parti di un conflitto. */
export function useSides(status: WorkTreeStatus): Sides {
  const { sides: words } = useMessages().changing.paused;
  const references = useWorkspaceState((state) => state.references);
  return useMemo(
    () => sidesOf(status, references.kind === 'ready' ? references.value : null, words),
    [status, references, words],
  );
}

/** Come raccontare un conflitto e le sue scelte. */
export interface ConflictWords {
  readonly sides: Sides;
  /** Che cosa hanno fatto al file le due parti. */
  readonly about: (conflict: ConflictKind) => string;
  readonly resolution: (resolution: Resolution) => string;
  readonly keepVersion: (side: ConflictSide) => string;
}

/** Fra due branch contano i nomi. Fra le proprie modifiche e quelle ricevute, chi le ha fatte. */
export function useConflictWords(status: WorkTreeStatus): ConflictWords {
  const { paused: messages } = useMessages().changing;
  const sides = useSides(status);
  if (status.paused?.kind === 'work_return') {
    const { about, resolution, keepVersion } = messages.workReturn;
    return {
      sides,
      about: (conflict) => about[conflict],
      resolution: (chosen) => resolution[chosen],
      keepVersion: (side) => keepVersion[side],
    };
  }
  return {
    sides,
    about: (conflict) => messages.about[conflict](sides),
    resolution: (chosen) => messages.resolution(chosen, sides),
    keepVersion: (side) => messages.keepVersion(sides[side]),
  };
}
