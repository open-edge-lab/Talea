import { useEffect } from 'react';
import { FailureNotice } from '../components/FailureNotice';
import { Icon } from '../components/Icon';
import { useMessages } from '../i18n/language';
import type { Messages } from '../i18n/messages';
import { useChanges, useChangesState } from '../workspace/context';
import type { Notice } from './changes-state';
import { HookRefusal } from './HookRefusal';

const SHORT_MS = 2600;
/** Un avviso da leggere con calma, o che propone di tornare indietro. */
const LONG_MS = 7000;
const SHORT: ReadonlySet<Notice['kind']> = new Set(['undone', 'interrupted']);

/** Avviso su ciò che è appena successo. Un errore resta finché non lo si chiude. */
export function NoticeBar() {
  const { notices, undo } = useMessages().changing;
  const messages = useMessages();
  const changes = useChanges();
  const notice = useChangesState((state) => state.notice);
  const canUndo = useChangesState((state) => state.undo !== null);
  const isBusy = useChangesState((state) => state.isBusy);

  useEffect(() => {
    if (notice === null || notice.kind === 'failed' || notice.kind === 'refused') {
      return;
    }
    const timer = setTimeout(changes.closeNotice, SHORT.has(notice.kind) ? SHORT_MS : LONG_MS);
    return () => clearTimeout(timer);
  }, [notice, changes]);

  if (notice?.kind === 'failed' || notice?.kind === 'refused') {
    return (
      <div className="toast toast-failure">
        {notice.kind === 'failed' ? (
          <FailureNotice failure={notice.failure} />
        ) : (
          <HookRefusal output={notice.output} />
        )}
        <button
          type="button"
          title={notices.close}
          aria-label={notices.close}
          onClick={changes.closeNotice}
          className="tool"
        >
          <Icon name="close" />
        </button>
      </div>
    );
  }
  return (
    // Sempre presente: i lettori di schermo annunciano solo ciò che cambia in un elemento già noto.
    <div role="status" className={notice === null && isBusy === false ? 'sr-only' : 'toast'}>
      {notice !== null && textOf(notice, messages)}
      {notice === null && isBusy === true && notices.busy}
      {canUndo === true && notice !== null && canBeUndone(notice) === true && (
        <button type="button" onClick={() => void changes.undo()}>
          <Icon name="undo" />
          {undo.button}
        </button>
      )}
    </div>
  );
}

/** Vero se accanto all'avviso ha senso proporre di tornare indietro. */
function canBeUndone(notice: Notice): boolean {
  return (
    notice.kind === 'done' ||
    notice.kind === 'done_with_remains' ||
    (notice.kind === 'abandoned' && notice.strayCommits > 0)
  );
}

function textOf(
  notice: Exclude<Notice, { kind: 'failed' | 'refused' }>,
  { changing: { notices } }: Messages,
): string {
  switch (notice.kind) {
    case 'done':
      return notices.done(notice.change);
    case 'undone':
      return notices.undone(notice.change);
    case 'done_with_remains': {
      const { change, isWorkStashed, strayCommits } = notice;
      // Riprendendo uno stash le modifiche tornano: può non farlo una versione che era in stage.
      const isStash = change.kind === 'stash_popped' || change.kind === 'stash_applied';
      const stashed = isStash === true ? notices.stagedVersionStashed : notices.workStashed;
      const remains = [
        ...(isWorkStashed === true ? [stashed] : []),
        ...(strayCommits > 0 ? [notices.strayCommits(strayCommits)] : []),
      ];
      return `${notices.done(change)}. ${remains.join(' ')}`;
    }
    case 'blocked':
      return notices.blocked(notice.files);
    case 'still_paused':
      return notice.needsCommit === true
        ? notices.commitFirst(notice.files)
        : notices.stillPaused(notice.files);
    case 'nothing_left':
      return notices.nothingLeft;
    case 'conflicts':
      return notice.isWorkWaiting === true
        ? `${notices.conflicts} ${notices.workWaiting}`
        : notices.conflicts;
    case 'abandoned': {
      const text = notice.isBranchBack === true ? notices.abandoned : notices.abandonedWithCommits;
      const remains = [
        ...(notice.isWorkStashed === true ? [notices.workStashed] : []),
        ...(notice.strayCommits > 0 ? [notices.strayCommits(notice.strayCommits)] : []),
      ];
      return remains.length === 0 ? text : `${text.replace(/\.$/, '')}. ${remains.join(' ')}`;
    }
    case 'drag_hint':
      return notices.dragHint;
    case 'unchanged':
      return notices.unchanged;
    case 'interrupted':
      return notices.interrupted;
  }
}
