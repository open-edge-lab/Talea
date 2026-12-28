import { useWorkspaceState } from '../workspace/context';

/** Con un'operazione in pausa, o dei conflitti aperti, prima va conclusa quella. */
export function useIsPaused(): boolean {
  return useWorkspaceState(
    ({ status }) =>
      status?.kind === 'ready' &&
      (status.value.paused !== null || status.value.conflicted.length > 0),
  );
}

/** Branch remoto che segue quello corrente, come `origin/main`. `null` se non è mai stato inviato. */
export function useHeadUpstream(): string | null {
  return useWorkspaceState(({ references }) => {
    if (references.kind !== 'ready' || references.value.head.kind !== 'branch') {
      return null;
    }
    const { name } = references.value.head;
    return references.value.branches.find((branch) => branch.name === name)?.upstream ?? null;
  });
}
