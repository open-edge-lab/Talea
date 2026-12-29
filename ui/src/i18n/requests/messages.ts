import type {
  CheckState,
  ChecksState,
  HostingService,
  MergeObstacle,
  MergeWay,
  Opinion,
  RequestState,
} from '../../generated/api';

/** Testi delle richieste di unione. Su GitHub sono pull request, su GitLab merge request. */
export interface RequestMessages {
  readonly names: Readonly<
    Record<HostingService, { readonly one: string; readonly many: string; readonly checks: string }>
  >;
  readonly list: {
    /** Segue il pulsante che collega un account. */
    readonly toSeeThem: string;
    readonly connect: (service: string) => string;
    readonly none: string;
    /** Quando sono troppe per elencarle tutte. */
    readonly more: (shown: number, total: number, service: string) => string;
    readonly project: string;
    readonly draft: string;
    readonly isWaitingForMe: string;
    readonly titleAndAuthor: (title: string, author: string) => string;
    readonly checks: (state: string) => string;
    readonly retry: string;
    readonly create: (one: string) => string;
  };
  /** Al posto del nome, se il suo account non c'è più. */
  readonly someone: string;
  readonly checkStates: Readonly<Record<ChecksState | CheckState, string>>;
  readonly opinions: Readonly<Record<Opinion, string>>;
  readonly ownOpinions: Readonly<Record<Opinion, string>>;
  readonly obstacles: Readonly<Record<MergeObstacle, (service: string) => string>>;
  readonly states: Readonly<Record<Exclude<RequestState, 'open'>, string>>;
  /** Per esempio "2 min". */
  readonly duration: (seconds: number) => string;
  readonly detail: {
    readonly open: (service: string) => string;
    readonly close: string;
    readonly draft: string;
    /** `branch` into `into`. */
    readonly into: string;
    /** `branch` from `project`. */
    readonly from: string;
    readonly tryIt: string;
    readonly isHere: string;
    /** Sul servizio c'è altro, e qui si vede ancora ciò che l'utente guardava. */
    readonly hasMoved: string;
    readonly showNewer: string;
    readonly ready: string;
    readonly merge: string;
    readonly approve: string;
    readonly askForChanges: string;
    readonly comment: string;
    readonly you: string;
    readonly reviews: string;
    readonly noReviews: string;
    readonly allChecks: (count: number) => string;
    readonly comments: (count: number, service: string) => string;
    readonly readingFiles: string;
  };
  readonly questions: {
    readonly no: string;
    readonly create: {
      readonly title: (one: string) => string;
      readonly from: (branch: string, commits: number | null, project: string) => string;
      /** Prima di crearla si inviano i commit che mancano. */
      readonly sendsFirst: string;
      readonly into: string;
      readonly name: string;
      readonly body: string;
      readonly reviewers: string;
      readonly draft: string;
      readonly yes: string;
    };
    readonly review: {
      readonly whatToChange: string;
      readonly comment: string;
      readonly text: string;
      readonly hint: (one: string, service: string) => string;
      readonly askForChanges: string;
      readonly send: string;
    };
    readonly merge: {
      readonly title: (branch: string, into: string) => string;
      readonly how: string;
      /** Ogni modo dice che cosa resterà nella storia: è l'unica differenza che conta. */
      readonly ways: Readonly<Record<MergeWay, string>>;
      readonly deleteBranch: (branch: string, remote: string) => string;
      readonly isDeletedBy: (service: string, branch: string) => string;
      readonly branchStays: string;
      readonly hint: (service: string) => string;
      readonly yes: string;
    };
  };
  readonly notices: {
    readonly created: (name: string, service: string) => string;
    readonly reviewersNotAsked: string;
    readonly approved: (name: string) => string;
    readonly changesAsked: (name: string) => string;
    readonly commented: (name: string) => string;
    readonly ready: (name: string) => string;
    readonly merged: (name: string, into: string) => string;
    /** Il branch remoto è rimasto, anche se l'utente voleva eliminarlo. */
    readonly branchKept: string;
    readonly needsBranch: string;
    readonly isUsualBranch: (branch: string, one: string) => string;
  };
}
