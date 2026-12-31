import { useEffect, useState } from 'react';
import type { ConflictContent, WorkTreeStatus } from '../generated/api';
import type { Failure } from '../transport/transport';
import { useWorkspace, useWorkspaceState } from '../workspace/context';
import { isConflict } from '../workspace/files';
import { withoutMark } from './byte-order-mark';
import type { DraftsStore } from './drafts';

/** Un testo da comporre. */
export type TextConflict = Extract<ConflictContent, { kind: 'text' }> & {
  /** Segno invisibile con cui comincia il file, che nei pezzi non c'è. */
  readonly mark: string;
};

export type WholeConflict = Extract<ConflictContent, { kind: 'whole' }>;

/** Ciò che si sa di un file in conflitto. */
export interface KnownConflict {
  /** L'ultimo contenuto arrivato: se una rilettura non riesce, chi sta scrivendo va avanti. */
  readonly content: TextConflict | WholeConflict | null;
  /** Perché l'ultima lettura non è riuscita. */
  readonly failure: Failure | null;
  /** Rilettura dei file a cui risale. */
  readonly readAt: number;
  /** Vero se non sono più le versioni con cui il file è stato aperto. */
  readonly isAnother: boolean;
  /** Vero se per quelle di prima si era già deciso qualcosa, che non è stato salvato. */
  readonly isLeavingWork: boolean;
}

const UNKNOWN: KnownConflict = {
  content: null,
  failure: null,
  readAt: -1,
  isAnother: false,
  isLeavingWork: false,
};

/** Si rilegge a ogni novità: il file può averlo salvato un altro programma. */
export function useConflict(path: string): KnownConflict {
  const { transport, repository, store } = useWorkspace();
  const { drafts } = store;
  const readAt = useWorkspaceState((state) => state.refreshes);
  const [known, setKnown] = useState(UNKNOWN);
  useEffect(() => {
    let isCurrent = true;
    const read = async () => {
      const result = await transport.call('conflict.read', { repository: repository.id, path });
      if (isCurrent === false) {
        return;
      }
      if (result.ok === false) {
        setKnown((before) => ({ ...before, failure: result.failure, readAt }));
        return;
      }
      const hadUnsaved = drafts.unsaved().some((draft) => draft.path === path);
      const content = prepare(drafts, path, result.value);
      setKnown((before) => {
        const isOther = before.content !== null && sourceOf(before.content) !== sourceOf(content);
        return {
          content,
          failure: null,
          readAt,
          isAnother: before.isAnother || isOther,
          isLeavingWork: before.isLeavingWork || (isOther && hadUnsaved),
        };
      });
    };
    void read();
    return () => {
      isCurrent = false;
    };
  }, [transport, repository, drafts, path, readAt]);
  return known;
}

/** Se le versioni sono quelle di prima restano anche gli stessi pezzi, e la bozza vale ancora. */
function prepare(
  drafts: DraftsStore,
  path: string,
  content: ConflictContent,
): TextConflict | WholeConflict {
  if (content.kind === 'whole') {
    return content;
  }
  const { parts, mark } = withoutMark(content.parts);
  return { ...content, parts: drafts.open(path, content.source, parts), mark };
}

function sourceOf(content: TextConflict | WholeConflict): string | null {
  return content.kind === 'text' ? content.source : null;
}

/** Stato della cartella, per chi guarda uno dei suoi conflitti. */
export interface ConflictStatus {
  /** L'ultimo in cui c'era quel conflitto. */
  readonly status: WorkTreeStatus | null;
  /** Vero se adesso non c'è più: l'operazione può essere finita da un'altra parte. */
  readonly isGone: boolean;
}

/** Se una rilettura non riesce resta ciò che si sapeva. */
export function useConflictStatus(path: string): ConflictStatus {
  const latest = useWorkspaceState(({ status }) =>
    status?.kind === 'ready' ? status.value : null,
  );
  const [known, setKnown] = useState(latest);
  const isListed = latest !== null && isConflict(latest, path);
  if (isListed === true && known !== latest) {
    setKnown(latest);
  }
  return {
    status: isListed === true ? latest : known,
    isGone: latest !== null && isListed === false,
  };
}
