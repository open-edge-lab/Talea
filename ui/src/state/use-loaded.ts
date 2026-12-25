import { useEffect, useState } from 'react';
import type { Result } from '../transport/transport';
import { LOADING, type Loadable, settled } from './loadable';

interface Answer<T> {
  readonly subject: unknown;
  readonly value: Loadable<T>;
}

/**
 * Valore chiesto al motore, riletto quando cambia `load` o `version`.
 *
 * Finché `subject` è lo stesso, durante la rilettura resta il valore di prima; una rilettura che
 * porta lo stesso contenuto non cambia nulla.
 */
export function useLoaded<T>(
  load: () => Promise<Result<T>>,
  options: { readonly subject: unknown; readonly version: unknown },
): Loadable<T> {
  const { subject, version } = options;
  const [answer, setAnswer] = useState<Answer<T> | null>(null);

  // biome-ignore lint/correctness/useExhaustiveDependencies: `version` serve proprio a far rileggere
  useEffect(() => {
    let isCurrent = true;
    const run = async () => {
      const value = settled(await load());
      if (isCurrent === true) {
        setAnswer((previous) =>
          previous !== null &&
          previous.subject === subject &&
          isSame(previous.value, value) === true
            ? previous
            : { subject, value },
        );
      }
    };
    void run();
    return () => {
      isCurrent = false;
    };
  }, [load, subject, version]);

  return answer !== null && answer.subject === subject ? answer.value : LOADING;
}

/** Confronta due risposte del motore: sono dati semplici, senza funzioni né riferimenti ciclici. */
export function isSame(one: unknown, other: unknown): boolean {
  return JSON.stringify(one) === JSON.stringify(other);
}
