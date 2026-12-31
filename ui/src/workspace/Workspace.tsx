import { useMemo } from 'react';
import { useStore } from 'zustand';
import { AccountsProvider } from '../accounts/accounts';
import { AuthorsProvider } from '../accounts/authors';
import { createRepositoryStore } from '../state/repository-store';
import type { Shell } from '../transport/session';
import type { Transport } from '../transport/transport';
import { WorkspaceProvider } from './context';
import { RepositoryScreen } from './RepositoryScreen';
import { useClosingQuestion } from './use-closing-question';
import { Welcome } from './Welcome';

/** Tutto ciò che si vede una volta collegati al motore. */
export function Workspace(props: { readonly transport: Transport; readonly shell: Shell }) {
  const { transport, shell } = props;
  const store = useMemo(() => createRepositoryStore(transport), [transport]);
  const { current, opening } = useStore(store.state);
  useClosingQuestion(store.hasUnsaved, shell);
  const opener = { shell, opening, open: store.open };
  const context = useMemo(
    () => (current === null ? null : { transport, openRepository: store.open, ...current }),
    [transport, store, current],
  );
  return (
    <AccountsProvider transport={transport}>
      {context === null ? (
        <Welcome transport={transport} opener={opener} />
      ) : (
        // La chiave fa ripartire la schermata da zero quando si apre un altro repository.
        <WorkspaceProvider key={context.repository.id} value={context}>
          <AuthorsProvider repository={context.repository.id}>
            <RepositoryScreen opener={opener} />
          </AuthorsProvider>
        </WorkspaceProvider>
      )}
    </AccountsProvider>
  );
}
