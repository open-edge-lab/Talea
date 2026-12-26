import type { WorkTreeStatus } from '../generated/api';

/**
 * Vero se un commit creato adesso non concluderebbe un'operazione in pausa.
 *
 * Fra un commit e l'altro di un rebase si può correggere qualcosa, registrarlo e andare avanti.
 */
export function canCommit({ paused, conflicted }: WorkTreeStatus): boolean {
  const isFree = paused === null || (paused.kind === 'rebase' && paused.commit === null);
  return isFree === true && conflicted.length === 0;
}
