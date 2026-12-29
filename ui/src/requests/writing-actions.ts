import type { Changing, ChangingParts } from '../changes/changing';
import { move } from '../changes/moving';
import type {
  ChangeRequest,
  LocalChanges,
  MergeWay,
  RemotePlace,
  RequestTarget,
  Verdict,
} from '../generated/api';
import type { WrittenRequest } from '../questions/question';
import { createNetwork } from '../remotes/network';
import type { Failure } from '../transport/transport';
import { knownRequests, type OpenedRequest } from './opened-request';
import type { ReadingRequests } from './reading-actions';

const REFERENCES = { references: true, files: false };

/** Ciò che si fa a una richiesta di unione. */
export interface WritingRequests {
  /** Passa al branch della richiesta aperta. */
  readonly tryRequest: () => Promise<void>;
  /** Propone il branch corrente. Se c'è già una richiesta per lui, la mostra. */
  readonly proposeRequest: () => Promise<void>;
  readonly approveRequest: () => Promise<void>;
  /** Chiede che cosa scrivere, e lo invia. */
  readonly commentRequest: (verdict: 'request_changes' | 'comment') => Promise<void>;
  readonly markRequestReady: () => Promise<void>;
  readonly mergeRequest: (request: ChangeRequest) => Promise<void>;
}

interface Around {
  readonly reading: ReadingRequests;
  /** Invia il branch corrente, e dice dov'è arrivato. `null` se non è riuscito, o se l'utente ci ha ripensato. */
  readonly send: () => Promise<RemotePlace | null>;
}

export function createWritingRequests(
  parts: ChangingParts,
  changing: Changing,
  { reading, send }: Around,
): WritingRequests {
  const { state } = parts;
  const repository = parts.repository.id;
  const { changes, ask, call, settle } = changing;
  const overNetwork = createNetwork(parts, changing);
  /** Ciò che l'utente ha scritto per un branch, e che non è ancora partito. */
  const drafts = new Map<string, WrittenRequest>();

  function fail(failure: Failure): void {
    changes.setState({ notice: { kind: 'failed', failure } });
  }

  /** Come la richiesta aperta si indica al motore. */
  function subject({ project, listed }: OpenedRequest) {
    const { number, head } = listed.request;
    return { place: project.place, number, head };
  }

  // Creare --------------------------------------------------------------------------------------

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

  // Rivedere ------------------------------------------------------------------------------------

  async function review(
    opened: OpenedRequest,
    verdict: Verdict,
    text: string,
  ): Promise<Failure | null> {
    const result = await call('change_request.review', { ...subject(opened), verdict, text });
    if (result?.ok !== true) {
      return result?.failure ?? null;
    }
    const { service } = opened.project;
    const { number } = opened.listed.request;
    changes.setState({ notice: { kind: 'request_reviewed', service, number, verdict } });
    void reading.readRequests();
    return null;
  }

  // Unire ---------------------------------------------------------------------------------------

  async function merge(opened: OpenedRequest, request: ChangeRequest): Promise<void> {
    const { project, listed } = opened;
    const { summary } = request;
    const { references } = state.getState();
    const head = references.kind === 'ready' ? references.value.head : null;
    const isHere = head?.kind === 'branch' && head.name === listed.localBranch;
    const remote = summary.source.kind === 'same_project' ? project.remote : null;
    const chosen = { isDeleting: false };
    const confirm = async (way: MergeWay, isDeleting: boolean) => {
      chosen.isDeleting = isDeleting;
      const merged = await call('change_request.merge', { ...subject(opened), way });
      return merged?.ok === false ? merged.failure : null;
    };
    const isMerged = await ask({
      kind: 'merge_request',
      project,
      request,
      remote,
      isHere,
      confirm,
    });
    if (isMerged === false) {
      // Se nel frattempo è cambiata, ora l'utente la vede com'è.
      await reading.readRequests();
      return;
    }
    const { service } = project;
    const { number, into, branch } = summary;
    parts.closeRequest();
    const isDeleting = chosen.isDeleting === true && remote !== null;
    const isBranchKept =
      isDeleting === true && (await deleteBranch(remote, branch, summary.head)) === false;
    if (project.remote !== null) {
      await fetchFrom(project.remote);
    }
    await reading.readRequests();
    changes.setState({
      notice: { kind: 'request_merged', service, number, into, isBranchKept },
    });
  }

  /** Elimina il branch appena unito, se nessuno ci ha aggiunto altro. */
  async function deleteBranch(remote: string, name: string, seen: string): Promise<boolean> {
    const input = { repository, remote, name, seen };
    const deleted = await overNetwork('send', () => call('push.delete_branch', input));
    const kind = deleted?.ok === true ? deleted.value.kind : 'refused';
    return kind === 'done' || kind === 'already_gone';
  }

  /** L'unione è avvenuta altrove: così si vede anche nel grafo. */
  async function fetchFrom(remote: string): Promise<void> {
    const input = { repository, remote, isAutomatic: false };
    const fetched = await overNetwork('receive', () => call('remote.fetch', input));
    await settle(fetched, REFERENCES);
  }

  return {
    tryRequest: async () => {
      const { request } = state.getState();
      if (request === null || changes.getState().network !== null) {
        return;
      }
      const { place, number } = subject(request);
      const run = (localChanges: LocalChanges) => {
        const input = { repository, place, number, localChanges };
        return overNetwork('receive', () => call('change_request.check_out', input));
      };
      await move(changing, run, { kind: 'switched', to: request.listed.localBranch });
    },
    proposeRequest: () => propose(),
    approveRequest: async () => {
      const { request } = state.getState();
      const failure = request === null ? null : await review(request, 'approve', '');
      if (failure !== null) {
        fail(failure);
      }
    },
    commentRequest: async (verdict) => {
      const { request } = state.getState();
      if (request !== null) {
        const { service } = request.project;
        const confirm = (text: string) => review(request, verdict, text);
        await ask({ kind: 'review_request', service, verdict, confirm });
      }
    },
    markRequestReady: async () => {
      const { request } = state.getState();
      if (request === null) {
        return;
      }
      const { place, number } = subject(request);
      const marked = await call('change_request.mark_ready', { place, number });
      if (marked?.ok === false) {
        fail(marked.failure);
        return;
      }
      const { service } = request.project;
      changes.setState({ notice: { kind: 'request_ready', service, number } });
      await reading.readRequests();
    },
    mergeRequest: async (details) => {
      const { request } = state.getState();
      if (request !== null) {
        await merge(request, details);
      }
    },
  };
}
