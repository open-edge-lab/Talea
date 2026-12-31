import type { ConflictKind, ConflictSide, PausedOperation, Resolution } from '../../generated/api';
import type { Sides, SideWords } from '../../paused/sides';

type Paused = PausedOperation['kind'];

/** Testi per un'operazione ferma a metà e per i suoi conflitti. */
export interface PausedMessages {
  readonly title: (paused: PausedOperation) => string;
  /** Che cosa si sta mettendo insieme, se si può dire con i nomi delle due parti. */
  readonly heading: (paused: Paused, sides: Sides) => string | null;
  /** Titolo quando ci sono dei conflitti ma nessuna operazione in pausa. */
  readonly conflicts: string;
  /** Conflitti che restano. */
  readonly left: (count: number) => string;
  readonly continue: Readonly<Record<Paused, string>>;
  readonly abandon: Readonly<Record<Paused, string>>;
  readonly skip: string;
  readonly running: string;
  /** Come si concludono i conflitti. */
  readonly hint: string;
  readonly list: string;
  readonly toResolve: (count: number) => string;
  readonly allResolved: string;
  /** Nell'editor si è scelto o scritto qualcosa che non è nel file. */
  readonly unsavedDraft: string;
  /** Che cosa hanno fatto al file le due parti. */
  readonly about: Readonly<Record<ConflictKind, (sides: Sides) => string>>;
  readonly resolution: (resolution: Resolution, sides: Sides) => string;
  readonly keep: string;
  readonly keepVersion: (side: string) => string;
  readonly edit: string;
  readonly resolve: string;
  readonly sides: SideWords;
  /** Si aggiunge se delle modifiche locali torneranno alla fine dell'operazione. */
  readonly workWaiting: string;
  /** Dopo un pull tornano le modifiche locali: le due parti sono quelle, e ciò che è arrivato. */
  readonly workReturn: {
    readonly left: (count: number) => string;
    readonly about: Readonly<Record<ConflictKind, string>>;
    readonly resolution: Readonly<Record<Resolution, string>>;
    readonly keepVersion: Readonly<Record<ConflictSide, string>>;
  };
  /** Modifiche messe da parte da Talea, che nessuno ha ancora rimesso a posto. */
  readonly leftBehind: {
    readonly explanation: string;
    readonly takeBack: string;
    readonly leave: string;
  };
}
