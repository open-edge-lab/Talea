import type { Changing, ChangingParts } from '../changes/changing';
import type { ChangeRequest, ErrorCode, ListedRequest, ProjectPlace } from '../generated/api';
import { createNetwork } from '../remotes/network';
import { createLatest } from '../state/latest';
import { LOADING, settled } from '../state/loadable';
import { isSame } from '../state/use-loaded';
import type { Failure } from '../transport/transport';
import { filesOfCommit } from '../workspace/files';
import { knownRequests, type OpenedRequest } from './opened-request';

/** Guardare le richieste di unione. */
export interface ReadingRequests {
  /** Rilegge le richieste aperte, e quella che si sta guardando. */
  readonly readRequests: () => Promise<void>;
  /** Passa alle richieste di un altro dei progetti proposti. */
  readonly chooseRequestsOf: (place: ProjectPlace) => Promise<void>;
  readonly openRequest: (listed: ListedRequest) => Promise<void>;
  /** Mostra com'è adesso quella aperta, se intanto è cambiata. */
  readonly showNewerRequest: () => Promise<void>;
  /** Riprova a leggere ciò che cambia. Se per scaricarlo serve qualcosa lo chiede. */
  readonly retryRequest: () => Promise<void>;
  readonly openRequestPage: () => Promise<void>;
}

/** Fallimenti che di solito passano da soli: ciò che si vedeva vale ancora. */
const TEMPORARY: ReadonlySet<ErrorCode> = new Set([
  'service_unreachable',
  'service_answer_invalid',
  'service_refused',
  'too_many_requests',
]);

export function createReadingRequests(parts: ChangingParts, changing: Changing): ReadingRequests {
  const { transport, state } = parts;
  const repository = parts.repository.id;
  const overNetwork = createNetwork(parts, changing);
  const lists = createLatest();
  const readings = createLatest();
  let chosen: ProjectPlace | null = null;

  async function readRequests(): Promise<void> {
    const isCurrent = lists.start();
    const result = await transport.call('change_request.list', { repository, place: chosen });
    if (isCurrent() === false) {
      return;
    }
    const known = state.getState().requests;
    const isTemporary = result.ok === false && passesByItself(result.failure);
    if (known.kind === 'ready' && isTemporary === true) {
      return;
    }
    const requests = settled(result);
    if (isSame(known, requests) === false) {
      state.setState({ requests });
    }
    await readOpened();
  }

  function update(change: Partial<OpenedRequest>): void {
    const { request } = state.getState();
    if (request !== null) {
      state.setState({ request: { ...request, ...change } });
    }
  }

  /**
   * Legge ciò che ancora non si sa della richiesta aperta, o che è cambiato. Dei commit nuovi avvisa soltanto, finché
   * l'utente non chiede di vederli: se no approverebbe, o unirebbe, qualcosa che non ha guardato.
   */
  async function readOpened({ canAsk = false, isNewerWanted = false } = {}): Promise<void> {
    const opened = state.getState().request;
    if (opened === null) {
      return;
    }
    const isCurrent = readings.start();
    const { place } = opened.project;
    const { number } = opened.listed.request;
    const result = await transport.call('change_request.read', { repository, place, number });
    if (isCurrent() === false) {
      return;
    }
    if (result.ok === false) {
      if (opened.details.kind !== 'ready') {
        update({ details: settled(result) });
      }
      return;
    }
    const { request, localBranch } = result.value;
    const seen = opened.details.kind === 'ready' ? opened.details.value : null;
    if (seen !== null && isNewerWanted === false && isAnother(seen, request) === true) {
      update({ hasMoved: true });
      return;
    }
    const isNew = seen === null || isAnother(seen, request);
    update({
      listed: { request: request.summary, localBranch },
      details: { kind: 'ready', value: request },
      hasMoved: false,
    });
    // Rileggendo da sé Talea non si collega: gli stessi commit portano gli stessi file, anche se il branch in cui vanno
    // è andato avanti, e ciò che non è riuscito si riprova quando lo chiede l'utente.
    if (isNew === true || canAsk === true || opened.files.kind === 'loading') {
      update({ files: LOADING });
      await readFiles(place, request, isCurrent, canAsk);
    }
  }

  /** Che cosa cambia si legge qui, come per un commit: prima ne servono i commit. */
  async function readFiles(
    place: ProjectPlace,
    { base, summary: { head } }: ChangeRequest,
    isCurrent: () => boolean,
    canAsk: boolean,
  ): Promise<void> {
    const input = { repository, place, base, head };
    const fetch = () =>
      canAsk === true
        ? changing.call('change_request.fetch', input)
        : transport.call('change_request.fetch', input);
    const fetched = await overNetwork('receive', fetch, { isQuiet: true });
    if (isCurrent() === false || fetched === null) {
      return;
    }
    if (fetched.ok === false) {
      update({ files: { kind: 'failed', failure: fetched.failure } });
      return;
    }
    const compared = fetched.value;
    const files = await transport.call('commit.files', { repository, ...compared });
    if (isCurrent() === false) {
      return;
    }
    if (files.ok === false) {
      update({ files: { kind: 'failed', failure: files.failure } });
      return;
    }
    const list = filesOfCommit(compared, files.value);
    update({ files: { kind: 'ready', value: { list, lineCounts: null } } });
    const counts = await transport.call('commit.line_counts', { repository, ...compared });
    if (isCurrent() === true && counts.ok === true) {
      const lineCounts = new Map(counts.value.map((count) => [count.path, count]));
      update({ files: { kind: 'ready', value: { list, lineCounts } } });
    }
  }

  return {
    readRequests,
    chooseRequestsOf: async (place) => {
      chosen = place;
      state.setState({ requests: LOADING });
      await readRequests();
    },
    openRequest: async (listed) => {
      const known = knownRequests(state.getState().requests);
      if (known === null) {
        return;
      }
      const locating = parts.showHead(listed.request.head);
      const { current: project } = known;
      const request = { project, listed, details: LOADING, files: LOADING, hasMoved: false };
      state.setState({ request });
      await Promise.all([locating, readOpened()]);
    },
    showNewerRequest: () => {
      // La differenza aperta è fra i commit di prima.
      state.setState({ openFile: null });
      return readOpened({ isNewerWanted: true });
    },
    retryRequest: () => readOpened({ canAsk: true }),
    openRequestPage: async () => {
      const { request } = state.getState();
      if (request === null) {
        return;
      }
      const { place } = request.project;
      const { number } = request.listed.request;
      const page = { kind: 'change_request', place, number } as const;
      const opened = await transport.call('page.open', { page });
      if (opened.ok === false) {
        changing.changes.setState({ notice: { kind: 'failed', failure: opened.failure } });
      }
    },
  };
}

function passesByItself(failure: Failure): boolean {
  return failure.kind !== 'engine' || TEMPORARY.has(failure.error.code);
}

/** Vero se ci sono altri commit, o se va in un altro branch: un parere dato prima non vale più. */
function isAnother({ summary: before }: ChangeRequest, { summary: now }: ChangeRequest): boolean {
  return before.head !== now.head || before.into !== now.into;
}
