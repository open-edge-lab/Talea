import type {
  ChangeRequest,
  CommitId,
  HostedProject,
  HostingService,
  LineCount,
  ListedRequest,
  OpenRequests,
  References,
  WorkTreeStatus,
} from '../generated/api';
import type { RequestMessages } from '../i18n/requests/messages';
import type { Loadable } from '../state/loadable';
import type { ListedFile } from '../workspace/files';

/** Una richiesta di unione, nel pannello di dettaglio. */
export interface OpenedRequest {
  readonly project: HostedProject;
  /** Com'è nell'elenco: si vede subito, mentre il resto arriva. */
  readonly listed: ListedRequest;
  readonly details: Loadable<ChangeRequest>;
  readonly files: Loadable<RequestFiles>;
  /**
   * Vero se intanto sul servizio è arrivato altro. Qui resta ciò che l'utente sta guardando: approvandola e unendola vale
   * solo quello.
   */
  readonly hasMoved: boolean;
}

/** Ciò che una richiesta cambia. */
export interface RequestFiles {
  readonly list: readonly ListedFile[];
  /** Arrivano dopo: richiedono il contenuto dei file. */
  readonly lineCounts: ReadonlyMap<string, LineCount> | null;
}

/** Vero se il branch corrente contiene già i commit di una richiesta: è fermo lì, o continua da lì. */
export function isTriedHere(
  { head, remoteBranches }: References,
  { upstream }: WorkTreeStatus,
  commit: CommitId,
): boolean {
  if (head.kind === 'unborn' || head.commit === commit) {
    return head.kind !== 'unborn';
  }
  // Con sopra dei commit dell'utente: ha tutto ciò che ha il branch del remoto, che è fermo a quello.
  return (
    upstream?.kind === 'tracked' &&
    upstream.behind === 0 &&
    remoteBranches.some(
      (branch) => `${branch.remote}/${branch.name}` === upstream.name && branch.commit === commit,
    )
  );
}

/** Le richieste di un progetto, se si conoscono. */
export type KnownRequests = Extract<OpenRequests, { kind: 'found' }>;

export function knownRequests(requests: Loadable<OpenRequests>): KnownRequests | null {
  return requests.kind === 'ready' && requests.value.kind === 'found' ? requests.value : null;
}

const SIGNS: Readonly<Record<HostingService, string>> = { github: '#', gitlab: '!' };

/** Come la si riconosce nel suo progetto: "#12" su GitHub, "!12" su GitLab. */
export function signOf(service: HostingService, number: number): string {
  return `${SIGNS[service]}${number}`;
}

/** Per esempio "Pull request #12". */
export function nameOfRequest(
  service: HostingService,
  number: number,
  { names }: RequestMessages,
): string {
  const { one } = names[service];
  return `${one.charAt(0).toUpperCase()}${one.slice(1)} ${signOf(service, number)}`;
}
