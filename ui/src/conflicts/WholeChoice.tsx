import type { ConflictKind, ConflictSide, WorkTreeStatus } from '../generated/api';
import type { ConflictMessages } from '../i18n/conflicts/messages';
import { useMessages } from '../i18n/language';
import { type ConflictWords, useConflictWords } from '../paused/use-sides';
import { useChanges } from '../workspace/context';
import type { WholeConflict } from './use-conflict';
import { SIDES } from './Versions';

/** Un file che non si può unire riga per riga: se ne sceglie una versione, o che non ci sia. */
export function WholeChoice(props: {
  readonly path: string;
  readonly content: WholeConflict;
  readonly status: WorkTreeStatus;
  readonly onResolved: () => void;
}) {
  const { path, content, status, onResolved } = props;
  const { reason, conflict, isWrittenByHand } = content;
  const { conflictEditor: messages } = useMessages();
  const words = useConflictWords(status);
  const changes = useChanges();
  const resolution = status.resolved.find((file) => file.path === path)?.resolution ?? null;
  const choose = async (side: ConflictSide) => {
    if ((await changes.chooseVersion(path, side)) === true) {
      onResolved();
    }
  };
  const explanation =
    reason === 'removed' ? describeRemoval(conflict, words, messages) : messages.whole[reason];
  return (
    <div className="compose-whole">
      <p>
        {resolution === null ? explanation : messages.chooseAgain(words.resolution(resolution))}
      </p>
      {isWrittenByHand && resolution !== 'edited' && <p>{messages.wholeWrittenByHand}</p>}
      <div className="flex flex-wrap justify-center gap-2">
        {answersTo(conflict).map(({ side, does }) => (
          <button
            key={side}
            type="button"
            className="button"
            aria-pressed={resolution === null ? undefined : resolution === side}
            onClick={() => void choose(side)}
          >
            {does === 'choose' ? words.keepVersion(side) : messages[does]}
          </button>
        ))}
      </div>
    </div>
  );
}

interface Answer {
  readonly side: ConflictSide;
  /** Se una parte non ha più il file, sceglierla vuol dire eliminarlo. */
  readonly does: 'choose' | 'keepFile' | 'keepIt' | 'deleteFile';
}

function answersTo(conflict: ConflictKind): readonly Answer[] {
  switch (conflict) {
    case 'deleted_by_us':
    case 'added_by_them':
      return [
        { side: 'theirs', does: conflict === 'added_by_them' ? 'keepIt' : 'keepFile' },
        { side: 'ours', does: 'deleteFile' },
      ];
    case 'deleted_by_them':
    case 'added_by_us':
      return [
        { side: 'ours', does: conflict === 'added_by_us' ? 'keepIt' : 'keepFile' },
        { side: 'theirs', does: 'deleteFile' },
      ];
    case 'both_deleted':
      return [{ side: 'ours', does: 'deleteFile' }];
    case 'both_modified':
    case 'both_added':
      return SIDES.map((side) => ({ side, does: 'choose' }));
  }
}

function describeRemoval(
  conflict: ConflictKind,
  words: ConflictWords,
  messages: ConflictMessages,
): string {
  const { ours, theirs } = words.sides;
  switch (conflict) {
    case 'deleted_by_us':
      return messages.removed(ours, theirs);
    case 'deleted_by_them':
      return messages.removed(theirs, ours);
    case 'added_by_us':
      return messages.fileOnlyIn(ours);
    case 'added_by_them':
      return messages.fileOnlyIn(theirs);
    default:
      return messages.removedByBoth;
  }
}
