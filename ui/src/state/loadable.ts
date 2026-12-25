import type { Failure, Result } from '../transport/transport';

/** Valore chiesto al motore, in ognuno dei momenti in cui può trovarsi. */
export type Loadable<T> =
  | { readonly kind: 'loading' }
  | { readonly kind: 'ready'; readonly value: T }
  | { readonly kind: 'failed'; readonly failure: Failure };

export const LOADING = { kind: 'loading' } as const;

export function settled<T>(result: Result<T>): Loadable<T> {
  return result.ok === true
    ? { kind: 'ready', value: result.value }
    : { kind: 'failed', failure: result.failure };
}
