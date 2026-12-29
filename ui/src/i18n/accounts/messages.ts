import type { AccountState } from '../../generated/api';

/** Testi degli account di GitHub e GitLab. `service` è il nome del servizio. */
export interface AccountMessages {
  readonly none: string;
  readonly title: string;
  readonly connect: (service: string) => string;
  readonly connectAgain: string;
  readonly withToken: string;
  readonly disconnect: string;
  /** Descrive il pulsante che scollega un account preciso. */
  readonly disconnectFrom: (login: string, server: string) => string;
  /** Scollegando Talea dimentica il permesso, ma solo il servizio può toglierlo. */
  readonly forgotten: (service: string) => string;
  readonly permissions: (service: string) => string;
  readonly states: Readonly<Record<Exclude<AccountState, 'valid'>, string>>;
  readonly signIn: {
    readonly title: (service: string) => string;
    readonly instructions: string;
    readonly code: string;
    readonly asking: (service: string) => string;
    readonly waiting: string;
    readonly confirming: (service: string) => string;
    readonly privacy: (service: string) => string;
    readonly open: (service: string) => string;
    readonly copyFailed: string;
    readonly no: string;
    readonly refused: (service: string) => string;
    readonly expired: string;
    readonly again: string;
  };
  readonly token: {
    readonly title: string;
    readonly explanation: string;
    readonly server: string;
    readonly serverExample: string;
    readonly token: string;
    readonly hint: string;
    readonly invalid: string;
    readonly yes: string;
    readonly no: string;
  };
}
