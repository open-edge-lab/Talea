import type { ChangeOutcome, LocalChanges, UndoLabel } from '../generated/api';
import type { Result } from '../transport/transport';
import type { Changing } from './changing';

const EVERYTHING = { references: true, files: true };

/** Com'è andata. Provando una richiesta si sa anche quanti altri commit ha il suo branch. */
export type Moved = ChangeOutcome & { readonly otherCommits?: number };

/** Operazione che riscrive dei file di lavoro, e che le modifiche locali possono intralciare. */
export type Move = (localChanges: LocalChanges) => Promise<Result<Moved> | null>;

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
  return finish(changing, await run('put_aside'), change);
}

/** Porta dove si sceglie fra due versioni. */
export async function showConflicts({
  changes,
  settle,
  showConflictList,
}: Changing): Promise<void> {
  await settle(null, EVERYTHING);
  // Ciò che si è messo da parte lo dice la striscia dell'operazione in pausa, finché aspetta.
  changes.setState({ notice: { kind: 'conflicts' } });
  showConflictList();
}

/** Dopo un'operazione riuscita dice di che cosa c'è una copia nel cestino, se c'è. */
export function tellOfTrash(
  { changes }: Changing,
  change: UndoLabel,
  keptInTrash: readonly string[],
): void {
  if (keptInTrash.length > 0) {
    const remains = { isWorkStashed: false, strayCommits: 0, otherCommits: 0, keptInTrash };
    changes.setState({ notice: { kind: 'done_with_remains', change, ...remains } });
  }
}

interface Situation {
  /** Vero se l'operazione era già in pausa. */
  readonly isPaused?: boolean;
}

/** Rilegge il repository e racconta com'è andata. */
export async function finish(
  changing: Changing,
  result: Result<Moved> | null,
  change: UndoLabel,
  { isPaused = false }: Situation = {},
): Promise<boolean> {
  const { changes, settle, showConflictList } = changing;
  if (result?.ok !== true) {
    await settle(result, EVERYTHING);
    return false;
  }
  const outcome = result.value;
  const { otherCommits = 0 } = outcome;
  switch (outcome.kind) {
    case 'done': {
      await settle(result, EVERYTHING, change);
      const { isWorkStashed, strayCommits, keptInTrash } = outcome;
      const hasRemains = isWorkStashed === true || strayCommits > 0 || keptInTrash.length > 0;
      if (hasRemains === true || otherCommits > 0) {
        const notice = { ...outcome, kind: 'done_with_remains', change, otherCommits } as const;
        changes.setState({ notice });
      }
      return true;
    }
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
      await showConflicts(changing);
      return false;
    case 'unchanged':
      await settle(result, EVERYTHING);
      changes.setState({
        notice:
          changing.isPaused() === true
            ? { kind: 'nothing_left' }
            : { kind: 'unchanged', otherCommits },
      });
      return true;
    case 'paused':
      // Che cosa manca lo dice la striscia dell'operazione in pausa.
      await settle(result, EVERYTHING);
      showConflictList();
      return false;
    case 'refused':
      await settle(result, EVERYTHING);
      changes.setState({ notice: { kind: 'refused', output: outcome.output } });
      return false;
  }
}
