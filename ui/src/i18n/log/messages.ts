import type { ChangingOperation } from '../../generated/api';
import type { Clock } from './clock';

/** Testi del pannello con i comandi eseguiti. */
export interface LogMessages extends Clock {
  readonly button: string;
  readonly buttonHint: string;
  readonly title: string;
  readonly close: string;
  readonly collapse: string;
  readonly expand: string;
  /** Precede la scelta fra le due qui sotto. */
  readonly shown: string;
  readonly changes: string;
  readonly all: string;
  readonly nothing: string;
  readonly noChanges: string;
  readonly running: string;
  readonly succeeded: string;
  readonly stopped: string;
  readonly notStarted: string;
  readonly exitCode: (code: number) => string;
  readonly otherFiles: (count: number) => string;
  /** Segno accanto a un comando che riceve dei dati, e che cosa vuol dire. */
  readonly input: string;
  readonly inputHint: string;
  readonly background: string;
  readonly reading: (operation: string) => string;
  /** Un'operazione nuova a cui manchi il nome non compila. */
  readonly operations: Readonly<Record<ChangingOperation, string>>;
}
