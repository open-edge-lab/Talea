import { useMemo } from 'react';
import { useStore } from 'zustand';
import { assertNever } from '../assert-never';
import { useMessages } from '../i18n/language';
import {
  createRepositoryStore,
  type RepositoryActions,
  type RepositoryState,
} from '../state/repository-store';
import type { Shell } from '../transport/session';
import type { Transport } from '../transport/transport';
import { AppHeader } from './AppHeader';
import { FailureNotice } from './FailureNotice';
import { OpenRepositoryForm } from './OpenRepositoryForm';
import { StatusView } from './StatusView';

/** Schermata principale, una volta collegati al motore. */
export function Workspace(props: { readonly transport: Transport; readonly shell: Shell }) {
  const { transport, shell } = props;
  const store = useMemo(() => createRepositoryStore(transport), [transport]);
  const state = useStore(store.state);
  return (
    <>
      <AppHeader transport={transport} />
      <OpenRepositoryForm
        shell={shell}
        isOpening={state.kind === 'opening'}
        onOpen={(path) => void store.actions.open(path)}
      />
      <CurrentRepository state={state} actions={store.actions} />
    </>
  );
}

function CurrentRepository(props: {
  readonly state: RepositoryState;
  readonly actions: RepositoryActions;
}) {
  const messages = useMessages();
  const { state, actions } = props;
  switch (state.kind) {
    case 'none':
    case 'opening':
      return null;
    case 'failed':
      return <FailureNotice failure={state.failure} />;
    case 'open':
      return (
        <section className="flex flex-col gap-3">
          <div className="flex items-baseline gap-3">
            <h2 className="text-lg font-semibold">{state.repository.name}</h2>
            <span className="min-w-0 flex-1 truncate font-mono text-xs text-muted">
              {state.repository.id}
            </span>
            <button type="button" onClick={() => void actions.refresh()} className="button">
              {messages.status.refresh}
            </button>
          </div>
          <StatusView state={state.status} />
        </section>
      );
    default:
      return assertNever(state);
  }
}
