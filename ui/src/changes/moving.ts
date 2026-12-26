import type { ChangeOutcome, LocalChanges, UndoLabel } from '../generated/api';
import type { Result } from '../transport/transport';
import type { Changing } from './changing';

const EVERYTHING = { references: true, files: true };

/** Operazione che riscrive dei file di lavoro, e che le modifiche locali possono intralciare. */
export type Move = (localChanges: LocalChanges) => Promise<Result<ChangeOutcome> | null>;

/**
 * Esegue uno spostamento. Se delle modifiche locali sono d'intralcio propone di metterle da parte.
 *
 * È vero se è riuscito.
 */
export async function move(changing: Changing, run: Move, change: UndoLabel): Promise<boolean> {
  const { ask } = changing;
  const result = await run('keep');
  if (result?.ok !== true || result.value.kind !== 'blocked') {
    return finish(changing, result, change);
  }
  const answer = { isDone: false };
  const confirm = async () => {
    answer.isDone = await finish(changing, await run('put_aside'), change, true);
    return null;
  };
  await ask({ kind: 'in_the_way', files: result.value.files, confirm });
  return answer.isDone;
}

/** Rilegge il repository e racconta com'è andata. `isWorkAside` se le modifiche locali sono da parte. */
export async function finish(
  changing: Changing,
  result: Result<ChangeOutcome> | null,
  change: UndoLabel,
  isWorkAside = false,
): Promise<boolean> {
  const { changes, settle, showChanges } = changing;
  if (result?.ok !== true) {
    await settle(result, EVERYTHING);
    return false;
  }
  const outcome = result.value;
  switch (outcome.kind) {
    case 'done':
      await settle(result, EVERYTHING, change);
      if (outcome.isWorkStashed === true) {
        changes.setState({ notice: { kind: 'work_stashed', change } });
      }
      return true;
    case 'blocked':
      changes.setState({ notice: { kind: 'blocked', files: outcome.files } });
      return false;
    case 'conflicts':
      await settle(result, EVERYTHING);
      changes.setState({ notice: { kind: 'conflicts', isWorkWaiting: isWorkAside } });
      showChanges();
      return false;
    case 'unchanged':
      await settle(result, EVERYTHING);
      changes.setState({ notice: { kind: 'unchanged' } });
      return true;
    case 'paused':
      // Che cosa manca lo dice la striscia dell'operazione in pausa.
      await settle(result, EVERYTHING);
      showChanges();
      return false;
    case 'refused':
      await settle(result, EVERYTHING);
      changes.setState({ notice: { kind: 'refused', output: outcome.output } });
      return false;
  }
}
