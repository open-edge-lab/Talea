import type { TransferPhase } from '../../generated/api';

/** Testi di ciò che passa dalla rete. */
export interface RemoteMessages {
  readonly receive: {
    readonly button: string;
    readonly hint: string;
    readonly more: string;
  };
  readonly interrupt: string;
  /** Che cosa sta succedendo, mentre si riceve. */
  readonly receiving: Readonly<Record<TransferPhase, string>>;
  readonly notices: {
    readonly fetched: string;
    /** Dopo il motivo di un fallimento. */
    readonly nothingChanged: string;
    readonly interrupted: string;
    readonly retry: string;
  };
  readonly questions: {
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
