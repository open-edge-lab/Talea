/** Valori che arrivano uno alla volta: chi ne guarda uno non viene disturbato dagli altri. */
export interface WatchedMap<Key, Value> {
  readonly get: (key: Key) => Value | undefined;
  readonly set: (key: Key, value: Value) => void;
  readonly watch: (key: Key, listener: () => void) => () => void;
  /** Dimentica i valori che nessuno guarda. */
  readonly forgetUnwatched: () => void;
  readonly size: () => number;
}

export function createWatchedMap<Key, Value>(): WatchedMap<Key, Value> {
  const values = new Map<Key, Value>();
  const listeners = new Map<Key, Set<() => void>>();
  return {
    get: (key) => values.get(key),
    set: (key, value) => {
      values.set(key, value);
      for (const listener of listeners.get(key) ?? []) {
        listener();
      }
    },
    watch: (key, listener) => {
      const watching = listeners.get(key) ?? new Set();
      listeners.set(key, watching.add(listener));
      return () => {
        watching.delete(listener);
        if (watching.size === 0) {
          listeners.delete(key);
        }
      };
    },
    forgetUnwatched: () => {
      for (const key of values.keys()) {
        if (listeners.has(key) === false) {
          values.delete(key);
        }
      }
    },
    size: () => values.size,
  };
}
