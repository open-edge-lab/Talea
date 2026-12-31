import type { ReactNode } from 'react';
import { FailureNotice } from '../components/FailureNotice';
import { Icon } from '../components/Icon';
import { useCopy } from '../details/use-copy';
import type { WorkTreeStatus } from '../generated/api';
import { useMessages } from '../i18n/language';
import { useConflictWords } from '../paused/use-sides';
import { useActions } from '../workspace/context';
import { changedFiles } from '../workspace/files';
import type { KnownConflict } from './use-conflict';

interface EditorNoticesProps {
  readonly path: string;
  readonly status: WorkTreeStatus;
  readonly conflict: KnownConflict;
  /** Vero se il file non è più in conflitto. */
  readonly isGone: boolean;
  readonly isWrittenByHand: boolean;
  /** Il risultato com'è adesso, da copiare. */
  readonly onRead: () => string;
}

/** Ciò che chi compone un file deve sapere prima di salvare. */
export function EditorNotices(props: EditorNoticesProps) {
  const { conflict, isGone, onRead } = props;
  const { conflictEditor: messages } = useMessages();
  const { outcome, copy } = useCopy();
  if (isGone === true) {
    return (
      <Notice isWarning>
        <span>{outcome === 'failed' ? messages.notCopied : messages.gone}</span>
        <button type="button" className="link shrink-0" onClick={() => void copy(onRead())}>
          {outcome === 'copied' ? messages.copied : messages.copyResult}
        </button>
      </Notice>
    );
  }
  return (
    <>
      {conflict.failure !== null && (
        <div className="px-4 py-2">
          <FailureNotice failure={conflict.failure} />
        </div>
      )}
      {conflict.isLeavingWork === true && (
        <Notice isWarning>
          <span>{messages.versionsChanged}</span>
        </Notice>
      )}
      <WrittenNotice {...props} />
    </>
  );
}

/** Avvisa se salvando si sostituisce qualcosa che l'utente ha già fatto. */
function WrittenNotice({ path, status, isWrittenByHand }: EditorNoticesProps) {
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
    <Notice isWarning={isEditedNow}>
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
    </Notice>
  );
}

function Notice(props: { readonly isWarning: boolean; readonly children: ReactNode }) {
  const { isWarning, children } = props;
  return (
    <p role="note" className="compose-notice">
      <Icon name={isWarning === true ? 'warning' : 'check'} />
      {children}
    </p>
  );
}
