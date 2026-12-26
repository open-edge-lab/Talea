import { useEffect } from 'react';
import { FailureNotice } from '../components/FailureNotice';
import { Icon } from '../components/Icon';
import { useMessages } from '../i18n/language';
import type { Messages } from '../i18n/messages';
import { useChanges, useChangesState } from '../workspace/context';
import type { Notice } from './changes-state';

const SHORT_MS = 2600;
/** Un avviso che propone di tornare indietro resta abbastanza per decidere. */
const LONG_MS = 6000;

/** Avviso su ciò che è appena successo. Un errore resta finché non lo si chiude. */
export function NoticeBar() {
  const { notices, undo } = useMessages().changing;
  const messages = useMessages();
  const changes = useChanges();
  const notice = useChangesState((state) => state.notice);

  useEffect(() => {
    if (notice === null || notice.kind === 'failed') {
      return;
    }
    const timer = setTimeout(changes.closeNotice, notice.kind === 'done' ? LONG_MS : SHORT_MS);
    return () => clearTimeout(timer);
  }, [notice, changes]);

  if (notice?.kind === 'failed') {
    return (
      <div className="toast toast-failure">
        <FailureNotice failure={notice.failure} />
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
    <div role="status" className={notice === null ? 'sr-only' : 'toast'}>
      {notice !== null && textOf(notice, messages)}
      {notice?.kind === 'done' && (
        <button type="button" onClick={() => void changes.undo()}>
          <Icon name="undo" />
          {undo.button}
        </button>
      )}
    </div>
  );
}

function textOf(
  notice: Exclude<Notice, { kind: 'failed' }>,
  { changing: { notices } }: Messages,
): string {
  switch (notice.kind) {
    case 'done':
      return notices.done(notice.change);
    case 'undone':
      return notices.undone(notice.change);
    case 'interrupted':
      return notices.interrupted;
  }
}
