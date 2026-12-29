import { SERVICE_NAMES } from '../accounts/services';
import { Icon } from '../components/Icon';
import type { ChangeRequest } from '../generated/api';
import { useMessages } from '../i18n/language';
import { useChanges, useChangesState, useWorkspaceState } from '../workspace/context';
import { isTriedHere, type OpenedRequest } from './opened-request';

/** Provare una richiesta, dirla pronta, unirla. E che cosa ancora lo impedisce. */
export function RequestCommands(props: {
  readonly opened: OpenedRequest;
  readonly request: ChangeRequest;
}) {
  const { opened, request } = props;
  const { isOwn, mergeWays, obstacle, state, summary } = request;
  const { requests: messages } = useMessages();
  const { detail } = messages;
  const changes = useChanges();
  const isBusy = useChangesState(({ network }) => network !== null);
  const isHere = useWorkspaceState(
    ({ references, status }) =>
      references.kind === 'ready' &&
      status?.kind === 'ready' &&
      isTriedHere(references.value, status.value, summary.head),
  );
  if (state !== 'open') {
    return <p className="mb-3.5 text-muted">{messages.states[state]}</p>;
  }
  return (
    <div className="mb-3.5 flex flex-wrap items-center gap-2">
      {isHere === true ? (
        <span className="text-muted">{detail.isHere}</span>
      ) : (
        <button
          type="button"
          disabled={isBusy === true || opened.hasMoved === true}
          onClick={() => void changes.tryRequest()}
          className="button"
        >
          {detail.tryIt}
        </button>
      )}
      {summary.isDraft === true && isOwn === true && (
        <button type="button" onClick={() => void changes.markRequestReady()} className="button">
          {detail.ready}
        </button>
      )}
      {summary.isDraft === false && mergeWays.length > 0 && (
        <button
          type="button"
          disabled={opened.hasMoved}
          onClick={() => void changes.mergeRequest(request)}
          className={obstacle === null ? 'button button-primary' : 'button'}
        >
          {detail.merge}
        </button>
      )}
      {obstacle !== null && (
        <p className="flex w-full gap-1.75">
          <span className="mt-0.5 text-changed">
            <Icon name="warning" />
          </span>
          {messages.obstacles[obstacle](SERVICE_NAMES[opened.project.service])}
        </p>
      )}
    </div>
  );
}
