import type { Changing, ChangingParts } from '../changes/changing';
import { move } from '../changes/moving';
import type { ChangeRequest, LocalChanges, MergeWay, Verdict } from '../generated/api';
import { createNetwork } from '../remotes/network';
import type { Failure } from '../transport/transport';
import type { OpenedRequest } from './opened-request';
import { type AroundRequests, createProposing } from './proposing-actions';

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

export function createWritingRequests(
  parts: ChangingParts,
  changing: Changing,
  around: AroundRequests,
): WritingRequests {
  const { state } = parts;
  const { reading } = around;
  const repository = parts.repository.id;
  const { changes, ask, call, settle } = changing;
  const overNetwork = createNetwork(parts, changing);
  function fail(failure: Failure): void {
    changes.setState({ notice: { kind: 'failed', failure } });
  }

  /** Come la richiesta aperta si indica al motore. */
  function subject({ project, listed }: OpenedRequest) {
    const { number, head } = listed.request;
    return { place: project.place, number, head };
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
    proposeRequest: createProposing(parts, changing, around),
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
