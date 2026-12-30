import { useEffect } from 'react';
import { FailureNotice } from '../components/FailureNotice';
import { Icon } from '../components/Icon';
import { useMessages } from '../i18n/language';
import type { Messages } from '../i18n/messages';
import { describeSending, PushRefusal } from '../remotes/sending-notices';
import { describeRequest, ProposeAfterPush } from '../requests/request-notices';
import { useChanges, useChangesState } from '../workspace/context';
import type { Notice } from './changes-state';
import { HookRefusal } from './HookRefusal';

const SHORT_MS = 2600;
/** Un avviso da leggere con calma, o che propone di tornare indietro. */
const LONG_MS = 7000;
const SHORT: ReadonlySet<Notice['kind']> = new Set([
  'undone',
  'interrupted',
  'network_interrupted',
  'fetched',
  'up_to_date',
  'nothing_to_push',
]);
/** Restano finché non li si chiude: spiegano perché qualcosa non è riuscito. */
const LASTING: ReadonlySet<Notice['kind']> = new Set([
  'failed',
  'refused',
  'network_failed',
  'push_refused',
]);

/** Avviso su ciò che è appena successo. Un errore resta finché non lo si chiude. */
export function NoticeBar() {
  const { notices, undo } = useMessages().changing;
  const messages = useMessages();
  const changes = useChanges();
  const notice = useChangesState((state) => state.notice);
  const canUndo = useChangesState((state) => state.undo !== null);
  const isBusy = useChangesState((state) => state.isBusy);

  useEffect(() => {
    if (notice === null || LASTING.has(notice.kind) === true) {
      return;
    }
    const isShort = SHORT.has(notice.kind) && hasMore(notice) === false;
    const timer = setTimeout(changes.closeNotice, isShort === true ? SHORT_MS : LONG_MS);
    return () => clearTimeout(timer);
  }, [notice, changes]);

  if (notice !== null && isRefusal(notice) === true) {
    return (
      <div className="toast toast-failure">
        <WhyNot notice={notice} />
        {notice.kind === 'network_failed' && (
          <button type="button" onClick={() => void notice.retry()} className="tool">
            <Icon name="refresh" />
            {messages.remotes.notices.retry}
          </button>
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
      {notice?.kind === 'pushed' && <ProposeAfterPush />}
    </div>
  );
}

/** Avvisi che spiegano perché qualcosa non è riuscito. */
type RefusalNotice = Extract<
  Notice,
  { kind: 'failed' | 'refused' | 'network_failed' | 'push_refused' }
>;

function isRefusal(notice: Notice): notice is RefusalNotice {
  return LASTING.has(notice.kind);
}

function WhyNot({ notice }: { readonly notice: RefusalNotice }) {
  switch (notice.kind) {
    case 'refused':
      return <HookRefusal output={notice.output} />;
    case 'push_refused':
      return <PushRefusal notice={notice} />;
    case 'failed':
    case 'network_failed':
      return <FailureNotice failure={notice.failure} />;
  }
}

/** Vero se dice anche qualcosa che l'utente non si aspetta. */
function hasMore(notice: Notice): boolean {
  return (
    (notice.kind === 'up_to_date' && notice.areOthersMissing === true) ||
    (notice.kind === 'fetched' && notice.notWritten > 0)
  );
}

/** Vero se accanto all'avviso ha senso proporre di tornare indietro. */
function canBeUndone(notice: Notice): boolean {
  return (
    notice.kind === 'done' ||
    notice.kind === 'done_with_remains' ||
    notice.kind === 'pulled' ||
    (notice.kind === 'abandoned' && notice.strayCommits > 0)
  );
}

function textOf(
  notice: Exclude<Notice, RefusalNotice>,
  { changing: { notices }, remotes, requests, sending }: Messages,
): string {
  switch (notice.kind) {
    case 'done':
      return notices.done(notice.change);
    case 'undone':
      return together(notices.undone(notice.change), [
        notice.areChoicesStashed === true && notices.choicesStashed,
        notice.keptInTrash.length > 0 && notices.keptInTrash(notice.keptInTrash),
      ]);
    case 'done_with_remains': {
      const { change, isWorkStashed, strayCommits, keptInTrash, otherCommits } = notice;
      // Riprendendo uno stash le modifiche tornano: può non farlo una versione che era in stage.
      const isStash = change.kind === 'stash_popped' || change.kind === 'stash_applied';
      const stashed = isStash === true ? notices.stagedVersionStashed : notices.workStashed;
      return together(notices.done(change), [
        isWorkStashed === true && stashed,
        strayCommits > 0 && notices.strayCommits(strayCommits),
        keptInTrash.length > 0 && notices.keptInTrash(keptInTrash),
        otherCommits > 0 && notices.otherCommits(otherCommits),
      ]);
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
      return notices.conflicts;
    case 'abandoned': {
      const { isPull, isBranchBack, isWorkStashed, strayCommits, areChoicesStashed } = notice;
      const { filesLeftBehind, keptInTrash } = notice;
      const abandoned = isPull === true ? remotes.notices.pullAbandoned : notices.abandoned;
      return together(isBranchBack === true ? abandoned : notices.abandonedWithCommits, [
        isWorkStashed === true && notices.workStashed,
        areChoicesStashed === true && notices.choicesStashed,
        strayCommits > 0 && notices.strayCommits(strayCommits),
        filesLeftBehind.length > 0 && notices.filesLeftBehind(filesLeftBehind),
        keptInTrash.length > 0 && notices.keptInTrash(keptInTrash),
      ]);
    }
    case 'drag_hint':
      return notices.dragHint;
    case 'unchanged': {
      const { otherCommits } = notice;
      return together(notices.unchanged, [otherCommits > 0 && notices.otherCommits(otherCommits)]);
    }
    case 'interrupted':
      return notices.interrupted;
    case 'network_interrupted':
      return notice.button === 'send' ? sending.notices.interrupted : remotes.notices.interrupted;
    case 'pushed':
    case 'nothing_to_push':
    case 'tag_pushed':
    case 'deleted_from_remote':
      return describeSending(notice, sending);
    case 'fetched':
      return together(remotes.notices.fetched, [
        notice.notWritten > 0 && remotes.notices.notWritten(notice.notWritten),
      ]);
    case 'pulled': {
      const { from, received, withdrawn, isWorkStashed, keptInTrash } = notice.outcome;
      return together(remotes.notices.pulled(from, received), [
        withdrawn > 0 && remotes.notices.withdrawn(withdrawn),
        isWorkStashed === true && notices.workStashed,
        keptInTrash.length > 0 && notices.keptInTrash(keptInTrash),
        notice.areOthersMissing === true && remotes.notices.othersMissing,
      ]);
    }
    case 'up_to_date':
      return together(remotes.notices.upToDate, [
        notice.areOthersMissing === true && remotes.notices.othersMissing,
      ]);
    case 'others_missing':
      return remotes.notices.othersMissing;
    case 'pulled_elsewhere':
      return remotes.notices.pulledElsewhere;
    case 'automatic_fetch':
      return remotes.notices.automatic(notice.isOn);
    case 'request_created':
    case 'request_reviewed':
    case 'request_ready':
    case 'request_merged':
    case 'request_needs_branch':
    case 'request_from_usual': {
      const [first = '', ...others] = describeRequest(notice, requests);
      return together(first, others);
    }
  }
}

/** Una frase e ciò che c'è da aggiungere. Da sola non ha bisogno di un punto. */
function together(text: string, additions: readonly (string | false)[]): string {
  const added = additions.filter((addition) => addition !== false);
  return added.length === 0 ? text : [`${text.replace(/\.$/, '')}.`, ...added].join(' ');
}
