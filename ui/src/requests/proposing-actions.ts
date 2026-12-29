import type { Changing, ChangingParts } from '../changes/changing';
import type { RemotePlace, RequestTarget } from '../generated/api';
import type { WrittenRequest } from '../questions/question';
import type { Failure } from '../transport/transport';
import { knownRequests } from './opened-request';
import type { ReadingRequests } from './reading-actions';

const REFERENCES = { references: true, files: false };

export interface AroundRequests {
  readonly reading: ReadingRequests;
  /** Invia il branch corrente, e dice dov'è arrivato. `null` se non è riuscito, o se l'utente ci ha ripensato. */
  readonly send: () => Promise<RemotePlace | null>;
}

/** Propone il branch corrente. Prima invia ciò che manca, e se qualcosa non riesce conserva ciò che è stato scritto. */
export function createProposing(
  parts: ChangingParts,
  changing: Changing,
  { reading, send }: AroundRequests,
): () => Promise<void> {
  const { state } = parts;
  const repository = parts.repository.id;
  const { changes, ask, call, settle } = changing;
  /** Ciò che l'utente ha scritto per un branch, e che non è ancora partito. */
  const drafts = new Map<string, WrittenRequest>();

  async function propose(failure: Failure | null = null): Promise<void> {
    const { requests, references } = state.getState();
    const known = knownRequests(requests);
    if (known === null || references.kind !== 'ready') {
      return;
    }
    const { service, place } = known.current;
    const { head } = references.value;
    if (head.kind !== 'branch') {
      changes.setState({ notice: { kind: 'request_needs_branch' } });
      return;
    }
    const branch = head.name;
    if (branch === known.usual) {
      changes.setState({ notice: { kind: 'request_from_usual', service, branch } });
      return;
    }
    const already = known.requests.find(({ localBranch }) => localBranch === branch);
    if (already !== undefined) {
      await reading.openRequest(already);
      return;
    }
    const target = await call('change_request.read_target', { place });
    if (target?.ok !== true) {
      await settle(target, REFERENCES);
      return;
    }
    const written = await askRequest(branch, target.value, failure);
    if (written !== null) {
      await create(branch, written);
    }
  }

  /** Mostra il modulo con titolo e testo già proposti, o come l'utente li aveva lasciati. */
  async function askRequest(
    branch: string,
    target: RequestTarget,
    failure: Failure | null,
  ): Promise<WrittenRequest | null> {
    const known = knownRequests(state.getState().requests);
    const usual = target.usual ?? target.branches[0];
    if (known === null || usual === undefined) {
      return null;
    }
    const { place } = known.current;
    const read = async (into: string) => {
      const proposal = await call('change_request.propose', { repository, place, branch, into });
      return proposal?.ok === true ? proposal.value : null;
    };
    const draft = drafts.get(branch);
    const proposal = await read(draft?.into ?? usual);
    let written: WrittenRequest | null = null;
    const initial = draft ?? {
      into: usual,
      title: proposal?.title ?? branch,
      body: proposal?.body ?? '',
      isDraft: false,
      reviewers: [],
    };
    await ask({
      kind: 'new_request',
      project: known.current,
      branch,
      target,
      initial,
      commits: proposal?.commits ?? null,
      failure,
      propose: read,
      confirm: async (request) => {
        written = request;
        return null;
      },
    });
    return written;
  }

  async function create(branch: string, written: WrittenRequest): Promise<void> {
    const known = knownRequests(state.getState().requests);
    if (known === null) {
      return;
    }
    // Se qualcosa non riesce, la prossima volta l'utente ritrova ciò che ha scritto.
    drafts.set(branch, written);
    const sent = await send();
    if (sent === null) {
      return;
    }
    const { service, place } = known.current;
    const { remote, name } = sent;
    const { into, title, body, isDraft, reviewers } = written;
    const created = await call('change_request.create', {
      repository,
      place,
      remote,
      branch: name,
      into,
      title,
      body,
      isDraft,
      reviewers,
    });
    if (created === null) {
      return;
    }
    if (created.ok === false) {
      await propose(created.failure);
      return;
    }
    drafts.delete(branch);
    await reading.readRequests();
    const { number, areReviewersAsked } = created.value;
    const requests = knownRequests(state.getState().requests)?.requests ?? [];
    const listed = requests.find(({ request }) => request.number === number);
    if (listed !== undefined) {
      void reading.openRequest(listed);
    }
    changes.setState({
      notice: { kind: 'request_created', service, number, areReviewersAsked },
    });
  }

  return () => propose();
}
