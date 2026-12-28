import type { TransferPhase } from '../../generated/api';

/** Testi di ciò che si invia a un remoto. */
export interface SendingMessages {
  readonly button: string;
  readonly hints: {
    readonly nothing: string;
    readonly publish: string;
    readonly ahead: (commits: number, to: string) => string;
    /** Si invia a un remoto diverso da quello da cui si riceve: quanti commit gli manchino non si sa. */
    readonly elsewhere: (remote: string) => string;
  };
  readonly more: string;
  readonly push: string;
  readonly withTags: string;
  readonly overwrite: string;
  /** Che cosa sta succedendo, mentre si invia. */
  readonly progress: Readonly<Record<TransferPhase, string>>;
  readonly menus: {
    readonly deleteBranch: (remote: string) => string;
    readonly tag: string;
    readonly deleteTag: string;
  };
  readonly notices: {
    /** `commits` manca se nel remoto il branch non c'era, o se è stato sostituito. */
    readonly pushed: (commits: number | null, to: string) => string;
    readonly tags: (tags: number) => string;
    readonly upToDate: string;
    /** Il server può aver finito di ricevere prima dell'interruzione. */
    readonly interrupted: string;
    readonly refusedByHook: string;
    readonly refusedInSilence: string;
    readonly refusedByServer: string;
    readonly tagPushed: (name: string, remote: string) => string;
    readonly tagUpToDate: (name: string, remote: string) => string;
    readonly tagTaken: (name: string, remote: string) => string;
    readonly deleted: (name: string) => string;
    readonly alreadyGone: (name: string) => string;
    readonly changed: (name: string) => string;
  };
  readonly questions: {
    readonly no: string;
    readonly publish: {
      readonly title: (branch: string) => string;
      readonly first: string;
      /** Il branch riceve da un altro, che si chiama in un altro modo. */
      readonly otherName: (branch: string, followed: string) => string;
      readonly remote: string;
      readonly name: string;
      /** Nel remoto c'è già un branch con quel nome. */
      readonly exists: string;
      readonly yes: string;
    };
    /** Ciò che si invia andrebbe dove l'utente non si aspetta. */
    readonly destination: {
      readonly title: string;
      readonly explanation: (remote: string, addresses: number) => string;
      readonly hint: string;
      readonly yes: string;
      readonly no: string;
    };
    readonly pullFirst: {
      readonly title: (commits: number) => string;
      readonly hint: string;
      readonly yes: string;
    };
    readonly overwrite: {
      readonly title: (to: string) => string;
      /** I commit nel remoto sono le versioni di prima di quelli dell'utente. */
      readonly ownRewrite: string;
      readonly nothingLost: string;
      readonly lost: (commits: number) => string;
      readonly hint: string;
      readonly merge: string;
      readonly yes: string;
      readonly no: string;
    };
    readonly deleteBranch: {
      readonly title: (name: string, remote: string) => string;
      readonly explanation: string;
      readonly onlyThere: (commits: number) => string;
      readonly yes: string;
      readonly no: string;
    };
    readonly deleteTag: {
      readonly title: (name: string) => string;
      readonly explanation: string;
      readonly yes: string;
      readonly no: string;
    };
    /** Sotto un elenco che mostra solo i commit più recenti. */
    readonly andOthers: (commits: number) => string;
  };
}
