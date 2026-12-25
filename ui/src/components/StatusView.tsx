import { assertNever } from '../assert-never';
import type { FileChange, Head, Upstream, WorkTreeStatus } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { Messages } from '../i18n/messages';
import type { StatusState } from '../state/repository-store';
import { FailureNotice } from './FailureNotice';
import { FileList, type FileRow } from './FileList';

/** Branch corrente e file modificati del repository aperto. */
export function StatusView(props: { readonly state: StatusState }) {
  const messages = useMessages();
  const { state } = props;
  switch (state.kind) {
    case 'not_applicable':
      return <p className="text-sm text-muted">{messages.status.bare}</p>;
    case 'loading':
      return <p className="text-sm text-muted">{messages.status.loading}</p>;
    case 'failed':
      return <FailureNotice failure={state.failure} />;
    case 'ready':
      return <ReadyStatus status={state.status} />;
    default:
      return assertNever(state);
  }
}

function ReadyStatus(props: { readonly status: WorkTreeStatus }) {
  const messages = useMessages();
  const { status } = props;
  const conflicted = status.conflicted.map(({ path, conflict }) => ({
    path,
    label: messages.conflicts[conflict],
    note: null,
  }));
  const untracked = status.untracked.map((path) => ({
    path,
    label: messages.status.untrackedFile,
    note: null,
  }));
  const changes = [conflicted, status.staged, status.unstaged, untracked];
  const isClean = changes.every((files) => files.length === 0);
  return (
    <div className="flex flex-col gap-4">
      <p className="flex flex-wrap items-baseline gap-x-3 text-sm">
        <strong data-testid="head" className="text-base">
          {describeHead(status.head, messages)}
        </strong>
        {status.upstream !== null && (
          <span className="text-muted">{describeUpstream(status.upstream, messages)}</span>
        )}
        {status.stashCount > 0 && (
          <span className="text-muted">{messages.status.stashes(status.stashCount)}</span>
        )}
      </p>
      {isClean === true && <p className="text-sm text-muted">{messages.status.clean}</p>}
      <FileList title={messages.sections.conflicted} rows={conflicted} />
      <FileList title={messages.sections.staged} rows={changeRows(status.staged, messages)} />
      <FileList title={messages.sections.unstaged} rows={changeRows(status.unstaged, messages)} />
      <FileList title={messages.sections.untracked} rows={untracked} />
    </div>
  );
}

function changeRows(files: readonly FileChange[], messages: Messages): readonly FileRow[] {
  return files.map(({ path, change }) => ({
    path,
    label: messages.changes[change.kind],
    note:
      change.kind === 'renamed' || change.kind === 'copied'
        ? messages.status.renamedFrom(change.from)
        : null,
  }));
}

function describeHead(head: Head, messages: Messages): string {
  switch (head.kind) {
    case 'branch':
      return head.name;
    case 'detached':
      return messages.status.detached(head.commit.slice(0, 8));
    case 'unborn':
      return messages.status.unborn(head.name);
    default:
      return assertNever(head);
  }
}

function describeUpstream(upstream: Upstream, messages: Messages): string {
  switch (upstream.kind) {
    case 'tracked':
      return messages.status.tracked(upstream.name, upstream.ahead, upstream.behind);
    case 'gone':
      return messages.status.gone(upstream.name);
    default:
      return assertNever(upstream);
  }
}
