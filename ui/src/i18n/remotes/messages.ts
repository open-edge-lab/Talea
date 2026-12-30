import type { LeftOutName, TransferPhase } from '../../generated/api';
import type { AddressProblem } from '../../remotes/addresses';

/** Testi di ciò che passa dalla rete. */
export interface RemoteMessages {
  readonly receive: {
    readonly button: string;
    readonly hint: string;
    /** Quanti commit aspettano di essere ricevuti. */
    readonly behind: (count: number) => string;
    readonly more: string;
    readonly merge: string;
    readonly rebase: string;
    readonly fetch: string;
    readonly stopAutomatic: string;
    readonly startAutomatic: string;
  };
  readonly interrupt: string;
  /** Che cosa sta succedendo, mentre si riceve. */
  readonly receiving: Readonly<Record<TransferPhase, string>>;
  readonly notices: {
    readonly fetched: string;
    readonly interrupted: string;
    readonly retry: string;
    readonly pulled: (from: string, commits: number) => string;
    /** Si aggiunge se dal branch sono usciti dei commit che nel remoto non ci sono più. */
    readonly withdrawn: (commits: number) => string;
    /** Branch che si sono scaricati, ma di cui qui non si è potuto scrivere il nome. */
    readonly notWritten: (branches: number) => string;
    readonly upToDate: string;
    /** Nel frattempo l'utente è passato a un altro branch. */
    /** Dopo un pull, che porta solo il branch che si segue. */
    readonly othersMissing: string;
    readonly pulledElsewhere: string;
    readonly pullAbandoned: string;
    readonly automatic: (isOn: boolean) => string;
  };
  /** Quali remoti conosce il repository, e che cosa seguono i suoi branch. */
  readonly settings: {
    readonly no: string;
    /** Accanto a un remoto di cui non si è ancora scaricato nulla. */
    readonly nothingYet: string;
    /** Accanto a un remoto: quanti suoi branch e tag non si scaricano. */
    readonly leftOut: (count: number) => string;
    readonly whyLeftOut: (branchOrTag: LeftOutName) => string;
    readonly othersLeftOut: (count: number) => string;
    /** Il remoto non c'è più, ma i suoi branch sì. */
    readonly gone: string;
    readonly addRemote: {
      readonly title: string;
      readonly name: string;
      readonly yes: string;
    };
    readonly renameRemote: {
      readonly title: (name: string) => string;
      readonly name: string;
      readonly yes: string;
    };
    readonly address: {
      readonly menu: string;
      readonly title: (name: string) => string;
      readonly explanation: string;
      /** Si invia a degli altri indirizzi, che restano. */
      readonly onlyReceives: (others: string) => string;
      /** Si invia lì, e anche a degli altri indirizzi. */
      readonly alsoSends: (others: string) => string;
      readonly hidden: string;
      readonly label: string;
      readonly example: string;
      readonly hint: string;
      readonly problems: Readonly<Record<AddressProblem, string>>;
      readonly yes: string;
    };
    readonly removeRemote: {
      readonly menu: string;
      readonly title: (name: string) => string;
      readonly explanation: string;
      readonly yes: string;
    };
    readonly follow: {
      readonly menu: string;
      readonly title: (branch: string) => string;
      readonly explanation: string;
      readonly branch: string;
      readonly nothing: string;
      readonly yes: string;
    };
  };
  readonly questions: {
    readonly rewritten: {
      readonly title: string;
      readonly withdrawn: (commits: number) => string;
      /** `own` è quanti commit ha l'utente, dopo quelli tolti. */
      readonly hint: (own: number) => string;
      readonly merge: string;
      readonly yes: (own: number) => string;
      readonly no: string;
    };
    readonly account: {
      readonly title: (server: string) => string;
      readonly user: string;
      readonly as: (user: string) => string;
      readonly password: string;
      readonly keep: string;
      readonly keepUntilClosed: string;
      readonly hint: string;
      /** La connessione non è cifrata. */
      readonly exposed: string;
      readonly yes: string;
      readonly no: string;
    };
    readonly passphrase: {
      readonly title: string;
      readonly explanation: (key: string) => string;
      readonly label: string;
      readonly hint: string;
      readonly yes: string;
      readonly no: string;
    };
    readonly unknownServer: {
      readonly title: (server: string) => string;
      readonly explanation: string;
      readonly hint: string;
      readonly yes: string;
      readonly no: string;
    };
    readonly other: {
      readonly title: string;
      readonly hint: string;
      readonly label: string;
      readonly yes: string;
      readonly no: string;
    };
  };
}
