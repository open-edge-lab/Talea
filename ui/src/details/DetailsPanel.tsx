import { type ReactNode, type RefObject, useLayoutEffect, useRef } from 'react';
import { FailureNotice } from '../components/FailureNotice';
import { useMessages } from '../i18n/language';
import type { Loadable } from '../state/loadable';
import { useWorkspaceState } from '../workspace/context';
import { ChangesView } from './ChangesView';
import { CommitView } from './CommitView';

/** Ciò che è scelto nel grafo: un commit o le modifiche locali. */
export function DetailsPanel() {
  const { details } = useMessages();
  const viewport = useRef<HTMLElement>(null);
  const selection = useWorkspaceState((state) => state.selection);
  const subject = selection.kind === 'commit' ? selection.id : selection.kind;

  // biome-ignore lint/correctness/useExhaustiveDependencies: a ogni nuova scelta si riparte dall'alto
  useLayoutEffect(() => {
    if (viewport.current !== null) {
      viewport.current.scrollTop = 0;
    }
  }, [subject]);

  return (
    <aside
      ref={viewport}
      aria-label={details.title}
      className="min-w-0 overflow-x-hidden overflow-y-auto border-l border-line bg-panel"
    >
      {/* Un solo figlio: chi disegna solo le righe visibili ne osserva l'altezza. */}
      <div>
        {selection.kind === 'commit' && <SelectedCommit viewport={viewport} />}
        {selection.kind === 'changes' && <LocalChanges viewport={viewport} />}
      </div>
    </aside>
  );
}

function SelectedCommit(props: { readonly viewport: RefObject<HTMLElement | null> }) {
  const contents = useWorkspaceState((state) => state.contents);
  return (
    <Loaded value={contents}>
      {(ready) => <CommitView contents={ready} viewport={props.viewport} />}
    </Loaded>
  );
}

function LocalChanges(props: { readonly viewport: RefObject<HTMLElement | null> }) {
  const status = useWorkspaceState((state) => state.status);
  return (
    status !== null && (
      <Loaded value={status}>
        {(ready) => <ChangesView status={ready} viewport={props.viewport} />}
      </Loaded>
    )
  );
}

function Loaded<T>(props: {
  readonly value: Loadable<T>;
  readonly children: (value: T) => ReactNode;
}) {
  const { details } = useMessages();
  const { value } = props;
  switch (value.kind) {
    case 'loading':
      // Di solito dura un attimo: il testo compare solo se l'attesa si allunga.
      return <p className="appear-late px-4 pt-4 text-muted">{details.loading}</p>;
    case 'failed':
      return (
        <div className="p-4">
          <FailureNotice failure={value.failure} />
        </div>
      );
    case 'ready':
      return props.children(value.value);
  }
}
