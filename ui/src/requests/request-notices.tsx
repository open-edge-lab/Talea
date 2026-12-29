import { SERVICE_NAMES } from '../accounts/services';
import type { RequestNotice } from '../changes/changes-state';
import { useMessages } from '../i18n/language';
import type { RequestMessages } from '../i18n/requests/messages';
import { useChanges, useWorkspaceState } from '../workspace/context';
import { knownRequests, nameOfRequest } from './opened-request';

/** Racconta com'è andato ciò che si è fatto a una richiesta. Ogni frase sta da sola. */
export function describeRequest(
  notice: RequestNotice,
  messages: RequestMessages,
): readonly string[] {
  const { notices, names } = messages;
  switch (notice.kind) {
    case 'request_needs_branch':
      return [notices.needsBranch];
    case 'request_from_usual':
      return [notices.isUsualBranch(notice.branch, names[notice.service].one)];
    default: {
      const name = nameOfRequest(notice.service, notice.number, messages);
      return describeDone(notice, name, messages);
    }
  }
}

function describeDone(
  notice: Exclude<RequestNotice, { kind: 'request_needs_branch' | 'request_from_usual' }>,
  name: string,
  { notices }: RequestMessages,
): readonly string[] {
  switch (notice.kind) {
    case 'request_created': {
      const created = notices.created(name, SERVICE_NAMES[notice.service]);
      return notice.areReviewersAsked === true ? [created] : [created, notices.reviewersNotAsked];
    }
    case 'request_reviewed': {
      const texts = {
        approve: notices.approved,
        request_changes: notices.changesAsked,
        comment: notices.commented,
      };
      return [texts[notice.verdict](name)];
    }
    case 'request_ready':
      return [notices.ready(name)];
    case 'request_merged': {
      const merged = notices.merged(name, notice.into);
      return notice.isBranchKept === true ? [merged, notices.branchKept] : [merged];
    }
  }
}

/** Dopo un invio propone il passo successivo, se ha senso. */
export function ProposeAfterPush() {
  const { requests: messages } = useMessages();
  const changes = useChanges();
  const service = useWorkspaceState(({ requests, references }) => {
    const known = knownRequests(requests);
    const head = references.kind === 'ready' ? references.value.head : null;
    if (known === null || head?.kind !== 'branch' || head.name === known.usual) {
      return null;
    }
    const isThere = known.requests.some(({ localBranch }) => localBranch === head.name);
    return isThere === true ? null : known.current.service;
  });
  return (
    service !== null && (
      <button type="button" onClick={() => void changes.proposeRequest()}>
        {messages.list.create(messages.names[service].one)}
      </button>
    )
  );
}
