import { useSyncExternalStore } from 'react';

const PREFIX = 'talea.';
const followers = new Set<() => void>();

/** Scelta dell'utente fra valori fissi, ricordata fra un avvio e l'altro. */
export function readPreference<T extends string>(
  name: string,
  values: readonly T[],
  initial: T,
): T {
  const saved = localStorage.getItem(PREFIX + name);
  return values.find((known) => known === saved) ?? initial;
}

/** Avvisa ogni volta che l'utente cambia una preferenza, qualunque sia. Restituisce come smettere. */
export function followPreferences(follower: () => void): () => void {
  followers.add(follower);
  return () => void followers.delete(follower);
}

/** Come [`readPreference`], e come cambiarla: lo vede tutta la pagina. */
export function usePreference<T extends string>(
  name: string,
  values: readonly T[],
  initial: T,
): readonly [T, (value: T) => void] {
  const value = useSyncExternalStore(followPreferences, () =>
    readPreference(name, values, initial),
  );
  const choose = (chosen: T) => {
    localStorage.setItem(PREFIX + name, chosen);
    for (const follower of followers) {
      follower();
    }
  };
  return [value, choose];
}
