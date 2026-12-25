import { useCallback } from 'react';
import type { FilterUse } from '../generated/api';
import { useLoaded } from '../state/use-loaded';
import { useWorkspace, useWorkspaceState } from './context';

/**
 * Filtri da cui dipendono i file indicati, e se l'utente si fida del repository. `null` finché non
 * si sa.
 */
export function useFilters(paths: readonly string[]): FilterUse | null {
  const { transport, repository } = useWorkspace();
  const version = useWorkspaceState((state) => state.trustChanges);
  const load = useCallback(
    () => transport.call('repo.filters', { repository: repository.id, paths }),
    [transport, repository, paths],
  );
  const filters = useLoaded(load, { subject: repository, version });
  return filters.kind === 'ready' ? filters.value : null;
}
