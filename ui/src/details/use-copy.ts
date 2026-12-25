import { useEffect, useState } from 'react';

const SHOWN_MS = 2000;

export type CopyOutcome = 'copied' | 'failed';

/** Copia un testo negli appunti; l'esito resta disponibile per un paio di secondi. */
export function useCopy(): {
  readonly outcome: CopyOutcome | null;
  readonly copy: (text: string) => Promise<void>;
} {
  const [outcome, setOutcome] = useState<CopyOutcome | null>(null);

  useEffect(() => {
    if (outcome === null) {
      return;
    }
    const timer = setTimeout(() => setOutcome(null), SHOWN_MS);
    return () => clearTimeout(timer);
  }, [outcome]);

  const copy = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setOutcome('copied');
    } catch {
      // Il browser può negare il permesso: non c'è altro da fare che dirlo.
      setOutcome('failed');
    }
  };
  return { outcome, copy };
}
