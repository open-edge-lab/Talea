import { useState } from 'react';

const PREFIX = 'talea.';

/** Scelta dell'utente fra valori fissi, ricordata fra un avvio e l'altro. */
export function usePreference<T extends string>(
  name: string,
  values: readonly T[],
  initial: T,
): readonly [T, (value: T) => void] {
  const [value, setValue] = useState<T>(() => {
    const saved = localStorage.getItem(PREFIX + name);
    return values.find((known) => known === saved) ?? initial;
  });
  const choose = (chosen: T) => {
    localStorage.setItem(PREFIX + name, chosen);
    setValue(chosen);
  };
  return [value, choose];
}
