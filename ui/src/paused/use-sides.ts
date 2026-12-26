import { useMemo } from 'react';
import type { WorkTreeStatus } from '../generated/api';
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
