import type { KeyboardEvent } from 'react';
import { FailureNotice } from '../components/FailureNotice';
import { Icon } from '../components/Icon';
import type { WorkTreeStatus } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { Messages } from '../i18n/messages';
import { useChanges, useChangesState } from '../workspace/context';
import { filesOfList } from '../workspace/files';
import { namesOfAll } from './file-actions';

/** Lunghezza oltre la quale molti programmi, e git stesso, troncano il titolo. */
const LONGEST_SUBJECT = 72;
/** Da qui in poi conviene vedere quanto manca. */
const LONG_SUBJECT = 50;

/** Messaggio del prossimo commit e pulsante per crearlo. */
export function CommitBox(props: { readonly status: WorkTreeStatus }) {
  const { status } = props;
  const { commit: messages } = useMessages().changing;
  const changes = useChanges();
  const draft = useChangesState((state) => state.draft);
  const isRunning = useChangesState((state) => state.commit.kind === 'running');
  const isAmending = draft.setAside !== null;
  const files = status.staged.length || namesOfAll(filesOfList(status, 'unstaged')).length;
  const canCommit = draft.subject.trim() !== '' && (files > 0 || isAmending === true);

  const commitWithKeys = (event: KeyboardEvent) => {
    if (event.key === 'Enter' && (event.ctrlKey || event.metaKey) && canCommit === true) {
      event.preventDefault();
      void changes.commit();
    }
  };

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        void changes.commit();
      }}
      onKeyDown={commitWithKeys}
      className="commit-box"
    >
      <input
        value={draft.subject}
        onChange={(event) => changes.write({ subject: event.target.value })}
        readOnly={isRunning}
        placeholder={messages.subjectHint}
        aria-label={messages.subject}
        autoComplete="off"
        className="field h-auto w-full py-1.75 font-semibold"
      />
      <textarea
        value={draft.body}
        onChange={(event) => changes.write({ body: event.target.value })}
        readOnly={isRunning}
        rows={3}
        placeholder={messages.bodyHint}
        aria-label={messages.body}
        className="field h-auto min-h-15.5 w-full resize-y py-1.75"
      />
      <div className="flex justify-between gap-4">
        {status.head.kind !== 'unborn' && (
          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={isAmending}
              disabled={isRunning}
              onChange={(event) => void changes.setAmending(event.target.checked)}
            />
            {messages.amend}
          </label>
        )}
        <Length length={draft.subject.length} />
      </div>
      <Outcome />
      {isRunning === true ? (
        <Running />
      ) : (
        <button type="submit" disabled={canCommit === false} className="button button-commit">
          {labelOf(status, isAmending, messages)}
          <Place head={status.head} />
        </button>
      )}
    </form>
  );
}

function labelOf(
  { staged }: WorkTreeStatus,
  isAmending: boolean,
  messages: Messages['changing']['commit'],
): string {
  if (isAmending === true) {
    return messages.amend;
  }
  return staged.length === 0 ? messages.commitAll : messages.commitFiles(staged.length);
}

function Length(props: { readonly length: number }) {
  const { commit: messages } = useMessages().changing;
  const { length } = props;
  const tone = length > LONGEST_SUBJECT ? 'text-changed' : 'text-muted';
  return (
    length > LONG_SUBJECT && (
      <span className={`ml-auto ${tone}`}>{messages.subjectLength(length, LONGEST_SUBJECT)}</span>
    )
  );
}

/** Dove finirà il commit. */
function Place(props: { readonly head: WorkTreeStatus['head'] }) {
  const { head } = props;
  const name = head.kind === 'detached' ? head.commit.slice(0, 7) : head.name;
  return (
    <span className="flex min-w-0 items-center gap-1.25 font-[450]">
      <Icon name="branch" />
      <span className="truncate">{name}</span>
    </span>
  );
}

/** Un hook può durare a lungo: si vede che il commit è in corso, e lo si può fermare. */
function Running() {
  const { commit: messages } = useMessages().changing;
  const changes = useChanges();
  return (
    <div role="status" className="flex h-9.5 items-center justify-between">
      {messages.running}
      <button type="button" onClick={() => void changes.interrupt()} className="button appear-late">
        {messages.interrupt}
      </button>
    </div>
  );
}

/** Perché l'ultimo commit non è stato creato. */
function Outcome() {
  const { commit: messages } = useMessages().changing;
  const outcome = useChangesState((state) => state.commit);
  switch (outcome.kind) {
    case 'idle':
    case 'running':
      return null;
    case 'failed':
      return <FailureNotice failure={outcome.failure} />;
    case 'nothing_staged':
      return (
        <p role="alert" className="notice">
          {messages.nothingStaged}
        </p>
      );
    case 'refused':
      return (
        <div role="alert" className="notice notice-error">
          <p>{outcome.output === '' ? messages.refusedInSilence : messages.refused}</p>
          {outcome.output !== '' && (
            <pre className="mt-2 max-h-60 overflow-auto font-mono text-xs whitespace-pre-wrap">
              {outcome.output}
            </pre>
          )}
        </div>
      );
  }
}
