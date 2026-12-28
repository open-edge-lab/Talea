import type { TransferPhase } from '../../generated/api';

/** Testi del clone di un repository. */
export interface CloningMessages {
  readonly button: string;
  readonly title: string;
  readonly danger: (version: string) => string;
  readonly address: string;
  readonly parent: string;
  readonly parentExample: string;
  readonly choose: string;
  readonly name: string;
  readonly place: (folder: string) => string;
  readonly yes: string;
  readonly no: string;
  readonly interrupt: string;
  readonly connecting: string;
  readonly progress: Readonly<Record<TransferPhase, string>>;
  readonly interrupted: string;
  readonly busy: string;
  /** La storia c'è tutta, ma qualche file no. */
  readonly missing: {
    readonly title: (name: string) => string;
    readonly interrupted: string;
    /** Precede ciò che ha scritto git. */
    readonly refused: string;
    readonly hint: string;
    readonly open: string;
  };
}
