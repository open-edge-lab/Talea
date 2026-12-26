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
  const result = await run('keep');
  if (result?.ok !== true || result.value.kind !== 'blocked') {
    return finish(changing, result, change);
  }
  const isAccepted = await changing.ask({ kind: 'in_the_way', files: result.value.files });
  if (isAccepted === false) {
    return false;
  }
  return finish(changing, await run('put_aside'), change, { isWorkAside: true });
}

interface Situation {
  /** Vero se le modifiche locali sono state messe da parte. */
  readonly isWorkAside?: boolean;
  /** Vero se l'operazione era già in pausa. */
  readonly isPaused?: boolean;
}

/** Rilegge il repository e racconta com'è andata. */
export async function finish(
  changing: Changing,
  result: Result<ChangeOutcome> | null,
  change: UndoLabel,
  { isWorkAside = false, isPaused = false }: Situation = {},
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
      if (outcome.isWorkStashed === true || outcome.strayCommits > 0) {
        const { isWorkStashed, strayCommits } = outcome;
        const notice = { kind: 'done_with_remains', change, isWorkStashed, strayCommits } as const;
        changes.setState({ notice });
      }
      return true;
    case 'blocked': {
      const { files } = outcome;
      if (isPaused === false) {
        changes.setState({ notice: { kind: 'blocked', files } });
        return false;
      }
      // Prima di fermarsi può essere andata avanti.
      await settle(result, EVERYTHING);
      changes.setState({
        notice: { kind: 'still_paused', files, needsCommit: changing.canCommit() },
      });
      return false;
    }
    case 'conflicts':
      await settle(result, EVERYTHING);
      changes.setState({ notice: { kind: 'conflicts', isWorkWaiting: isWorkAside } });
      showChanges();
      return false;
    case 'unchanged':
      await settle(result, EVERYTHING);
      changes.setState({
        notice: { kind: changing.isPaused() === true ? 'nothing_left' : 'unchanged' },
      });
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
