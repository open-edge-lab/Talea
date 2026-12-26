import { Icon } from '../components/Icon';
import type { WorkTreeStatus } from '../generated/api';
import { useMessages } from '../i18n/language';
import { useChanges, useChangesState, useWorkspaceState } from '../workspace/context';

/** Striscia che dice che cosa manca a un'operazione ferma a metà, e come uscirne. */
export function PausedBar() {
  const status = useWorkspaceState((state) =>
    state.status?.kind === 'ready' ? state.status.value : null,
  );
  if (status === null || (status.paused === null && status.conflicted.length === 0)) {
    return null;
  }
  return <Bar status={status} />;
}

function Bar(props: { readonly status: WorkTreeStatus }) {
  const { paused, conflicted, resolved } = props.status;
  const { paused: messages } = useMessages().changing;
  const left = conflicted.length;
  return (
    <div className="paused">
      <div role="status" className="paused-state">
        <Icon name="warning" />
        <p className="min-w-0">
          <strong className="font-[650]">
            {paused === null ? messages.conflicts : messages.title(paused)}
          </strong>{' '}
          {(left > 0 || resolved.length > 0) && messages.left(left)}
        </p>
      </div>
      {paused !== null && (
        <div className="paused-commands">
          <Commands paused={paused} left={left} />
        </div>
      )}
    </div>
  );
}

function Commands(props: {
  readonly paused: NonNullable<WorkTreeStatus['paused']>;
  /** Conflitti ancora da risolvere. */
  readonly left: number;
}) {
  const { paused, left } = props;
  const { paused: messages, commit } = useMessages().changing;
  const changes = useChanges();
  const isResuming = useChangesState((state) => state.isResuming);
  if (isResuming === true) {
    // Un hook può durare a lungo, e fermandolo non cambia nulla. Un rebase invece non si ferma a metà.
    const canStop = paused.kind !== 'rebase' && paused.kind !== 'apply_patches';
    return (
      <>
        <span>{messages.running}</span>
        {canStop === true && (
          <button
            type="button"
            onClick={() => void changes.interrupt()}
            className="button h-7 appear-late"
          >
            {commit.interrupt}
          </button>
        )}
      </>
    );
  }
  return (
    <>
      <button type="button" onClick={() => void changes.abandonPaused()} className="button h-7">
        {messages.abandon[paused.kind]}
      </button>
      {(paused.kind === 'rebase' || paused.kind === 'apply_patches') && (
        <button type="button" onClick={() => void changes.skipPaused()} className="button h-7">
          {messages.skip}
        </button>
      )}
      <button
        type="button"
        disabled={left > 0}
        onClick={() => void changes.continuePaused()}
        className="button button-primary h-7"
      >
        {messages.continue[paused.kind]}
      </button>
    </>
  );
}
