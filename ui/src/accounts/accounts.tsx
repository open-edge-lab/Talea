import { createContext, type ReactNode, useCallback, useContext, useMemo, useState } from 'react';
import type { ConnectedAccount } from '../generated/api';
import type { Loadable } from '../state/loadable';
import { useLoaded } from '../state/use-loaded';
import type { Failure, Transport } from '../transport/transport';
import { createPictures, type Pictures } from './pictures';

/** Gli account collegati, gli stessi in ogni schermata. */
export interface Accounts {
  readonly transport: Transport;
  readonly list: Loadable<readonly ConnectedAccount[]>;
  /** Cambia quando se ne collega o se ne scollega uno: chi ha chiesto qualcosa a un servizio lo richiede. */
  readonly version: number;
  /** Rilegge l'elenco: se ne è appena collegato uno, o un servizio ne ha rifiutato uno. */
  readonly refresh: () => void;
  readonly disconnect: (server: string) => Promise<Failure | null>;
  readonly pictures: Pictures;
}

const Context = createContext<Accounts | null>(null);

export function AccountsProvider(props: {
  readonly transport: Transport;
  readonly children: ReactNode;
}) {
  const { transport } = props;
  const [version, setVersion] = useState(0);
  const load = useCallback(() => transport.call('account.list', {}), [transport]);
  const list = useLoaded(load, { subject: transport, version });
  const refresh = useCallback(() => setVersion((current) => current + 1), []);
  const pictures = useMemo(() => createPictures(transport), [transport]);
  const accounts = useMemo(
    () => ({
      transport,
      list,
      version,
      refresh,
      pictures,
      disconnect: async (server: string) => {
        const result = await transport.call('account.disconnect', { server });
        refresh();
        return result.ok === true ? null : result.failure;
      },
    }),
    [transport, list, version, refresh, pictures],
  );
  return <Context value={accounts}>{props.children}</Context>;
}

export function useAccounts(): Accounts {
  const accounts = useContext(Context);
  if (accounts === null) {
    throw new Error('This component needs the connected accounts');
  }
  return accounts;
}

const NOBODY: readonly ConnectedAccount[] = [];

/** Gli account conosciuti: nessuno, finché il motore non risponde. */
export function useKnownAccounts(): readonly ConnectedAccount[] {
  const { list } = useAccounts();
  return list.kind === 'ready' ? list.value : NOBODY;
}
