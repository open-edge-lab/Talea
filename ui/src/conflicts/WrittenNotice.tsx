import { Icon } from '../components/Icon';
import type { WorkTreeStatus } from '../generated/api';
import { useMessages } from '../i18n/language';
import { useConflictWords } from '../paused/use-sides';
import { useActions } from '../workspace/context';
import { changedFiles } from '../workspace/files';

/** Avvisa se salvando si sostituisce qualcosa che l'utente ha già fatto. */
export function WrittenNotice(props: {
  readonly path: string;
  readonly status: WorkTreeStatus;
  readonly isWrittenByHand: boolean;
}) {
  const { path, status, isWrittenByHand } = props;
  const { conflictEditor: messages } = useMessages();
  const words = useConflictWords(status);
  const actions = useActions();
  const resolution = status.resolved.find((file) => file.path === path)?.resolution ?? null;
  // Anche un file già risolto può essere stato corretto dopo.
  const isEditedNow = isWrittenByHand && resolution !== 'edited';
  if (resolution === null && !isEditedNow) {
    return null;
  }
  const file = changedFiles(status).find((changed) => changed.path === path);
  return (
    <p role="note" className="compose-notice">
      <Icon name={isEditedNow ? 'warning' : 'check'} />
      <span>
        {isEditedNow || resolution === null
          ? messages.writtenByHand
          : resolution === 'edited'
            ? messages.resolvedByHand
            : messages.alreadyResolved(words.resolution(resolution))}
      </span>
      {file !== undefined && (
        <button type="button" className="link shrink-0" onClick={() => actions.openFile(file)}>
          {messages.showFile}
        </button>
      )}
    </p>
  );
}
