import { useCallback } from 'react';
import type { ProgramUse } from '../generated/api';
import { useLoaded } from '../state/use-loaded';
import { useWorkspace, useWorkspaceState } from './context';

/**
 * Programmi che il repository può far partire, se i file indicati ne hanno bisogno e se l'utente si fida.
 * `null` finché non si sa.
 */
export function usePrograms(paths: readonly string[]): ProgramUse | null {
  const { transport, repository } = useWorkspace();
  const version = useWorkspaceState((state) => state.trustChanges);
  const load = useCallback(
    () => transport.call('repo.programs', { repository: repository.id, paths }),
    [transport, repository, paths],
  );
  const programs = useLoaded(load, { subject: repository, version });
  return programs.kind === 'ready' ? programs.value : null;
}
