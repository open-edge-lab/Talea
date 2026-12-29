import { type ReactNode, useLayoutEffect, useRef } from 'react';
import { ChangesView } from '../changes/ChangesView';
import { FailureNotice } from '../components/FailureNotice';
import { useMessages } from '../i18n/language';
import { RequestPanel } from '../requests/RequestPanel';
import type { Loadable } from '../state/loadable';
import { useWorkspaceState } from '../workspace/context';
import { CommitView } from './CommitView';

/** Ciò che è scelto: una richiesta di unione, o nel grafo un commit o le modifiche locali. */
export function DetailsPanel() {
  const { details } = useMessages();
  const kind = useWorkspaceState((state) => state.selection.kind);
  const request = useWorkspaceState((state) => state.request);
  return (
    <aside aria-label={details.title} className="min-w-0 border-l border-line bg-panel">
      {request !== null && <RequestPanel opened={request} />}
      {request === null && kind === 'commit' && <SelectedCommit />}
      {request === null && kind === 'changes' && <LocalChanges />}
    </aside>
  );
}

function SelectedCommit() {
  const viewport = useRef<HTMLDivElement>(null);
  const contents = useWorkspaceState((state) => state.contents);
  const commit = useWorkspaceState(({ selection }) =>
    selection.kind === 'commit' ? selection.id : null,
  );

  // biome-ignore lint/correctness/useExhaustiveDependencies: a ogni nuova scelta si riparte dall'alto
  useLayoutEffect(() => {
    if (viewport.current !== null) {
      viewport.current.scrollTop = 0;
    }
  }, [commit]);

  return (
    <div ref={viewport} className="h-full overflow-x-hidden overflow-y-auto">
      {/* Un solo figlio: chi disegna solo le righe visibili ne osserva l'altezza. */}
      <div>
        <Loaded value={contents}>
          {(ready) => <CommitView contents={ready} viewport={viewport} />}
        </Loaded>
      </div>
    </div>
  );
}

function LocalChanges() {
  const status = useWorkspaceState((state) => state.status);
  return (
    status !== null && <Loaded value={status}>{(ready) => <ChangesView status={ready} />}</Loaded>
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
