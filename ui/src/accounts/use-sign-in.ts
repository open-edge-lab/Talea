import { useCallback, useEffect, useRef, useState } from 'react';
import type { ConnectedAccount, HostingService } from '../generated/api';
import { createLatest } from '../state/latest';
import type { Failure, Transport } from '../transport/transport';

/** A che punto è un accesso. */
export type SignInStep =
  | { readonly kind: 'asking' }
  /** Il codice c'è: tocca all'utente. */
  | { readonly kind: 'waiting'; readonly code: string }
  | { readonly kind: 'ended'; readonly why: 'refused' | 'expired' }
  | { readonly kind: 'failed'; readonly failure: Failure };

export interface SignIn {
  readonly step: SignInStep;
  /** Chiede un altro codice. */
  readonly start: () => void;
  /** Apre la pagina in cui scrivere il codice. */
  readonly openPage: () => Promise<Failure | null>;
}

/** Collega un account con un codice. Comincia da sé, e se la finestra si chiude ci rinuncia. */
export function useSignIn(options: {
  readonly transport: Transport;
  readonly service: HostingService;
  readonly onConnected: (account: ConnectedAccount) => void;
}): SignIn {
  const { transport, service } = options;
  const [step, setStep] = useState<SignInStep>({ kind: 'asking' });
  const attempts = useRef(createLatest());
  const connected = useRef(options.onConnected);
  useEffect(() => {
    connected.current = options.onConnected;
  });

  const start = useCallback(() => {
    const isCurrent = attempts.current.start();
    const show = (next: SignInStep) => {
      if (isCurrent() === true) {
        setStep(next);
      }
    };
    const run = async () => {
      show({ kind: 'asking' });
      const offer = await transport.call('account.connect', { service });
      if (offer.ok === false) {
        show({ kind: 'failed', failure: offer.failure });
        return;
      }
      if (isCurrent() === false) {
        return;
      }
      const { code } = offer.value;
      show({ kind: 'waiting', code });
      const outcome = await transport.call('account.await', { code });
      if (outcome.ok === false) {
        show({ kind: 'failed', failure: outcome.failure });
      } else if (outcome.value.kind === 'connected') {
        connected.current(outcome.value.account);
      } else if (outcome.value.kind !== 'interrupted') {
        show({ kind: 'ended', why: outcome.value.kind });
      }
    };
    void run();
  }, [transport, service]);

  useEffect(() => {
    start();
    const { current } = attempts;
    return () => {
      // Da qui in poi nessuna risposta conta più.
      current.start();
      void transport.call('account.interrupt', {});
    };
  }, [start, transport]);

  const openPage = async () => {
    const result = await transport.call('page.open', { page: { kind: 'sign_in' } });
    return result.ok === true ? null : result.failure;
  };

  return { step, start, openPage };
}
