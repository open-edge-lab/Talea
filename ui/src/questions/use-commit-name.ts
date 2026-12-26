import { useCallback } from 'react';
import type { CommitId } from '../generated/api';
import { useLoaded } from '../state/use-loaded';
import { useWorkspace } from '../workspace/context';

/** SHA breve e titolo di un commit; solo lo SHA finché il titolo non arriva. */
export function useCommitName(commit: CommitId): string {
  const { transport, repository } = useWorkspace();
  const load = useCallback(
    () => transport.call('commit.show', { repository: repository.id, commit }),
    [transport, repository, commit],
  );
  const shown = useLoaded(load, { subject: commit, version: 0 });
  const id = commit.slice(0, 7);
  return shown.kind === 'ready' ? `${id}, ${shown.value.subject}` : id;
}
