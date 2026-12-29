import type { TransferPhase } from '../../generated/api';

/** Testi del clone di un repository. */
export interface CloningMessages {
  readonly button: string;
  readonly title: string;
  readonly danger: (version: string) => string;
  readonly address: string;
  /** Al posto di `address`, se si può anche scegliere un progetto. */
  readonly projectOrAddress: string;
  readonly searchExample: string;
  /** I progetti degli account collegati. */
  readonly projects: {
    readonly title: string;
    readonly private: string;
    readonly loading: string;
    readonly none: string;
    readonly missing: string;
    readonly askApproval: string;
    /** `connect` GitHub `or` GitLab `toChoose`. */
    readonly connect: string;
    readonly or: string;
    readonly toChoose: string;
  };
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
