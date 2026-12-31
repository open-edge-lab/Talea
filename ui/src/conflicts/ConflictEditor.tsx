import { useEffect, useMemo, useRef } from 'react';
import { FailureNotice } from '../components/FailureNotice';
import type { ConflictPart } from '../generated/api';
import { useMessages } from '../i18n/language';
import { isSame, useLoaded } from '../state/use-loaded';
import type { OutputOf, Result, Transport } from '../transport/transport';
import { useActions, useWorkspace, useWorkspaceState } from '../workspace/context';
import { Composer } from './Composer';
import { EditorHeader } from './EditorHeader';
import { WholeChoice } from './WholeChoice';

/** Un file in conflitto: le due versioni, e che cosa ne esce. Sta al posto del grafo finché non si torna indietro. */
export function ConflictEditor(props: { readonly path: string }) {
  const { path } = props;
  const { conflictEditor: messages } = useMessages();
  const panel = useRef<HTMLElement>(null);
  const status = useWorkspaceState((state) =>
    state.status?.kind === 'ready' ? state.status.value : null,
  );
  const content = useConflict(path);
  const onResolved = useNextConflict(path);

  // Così i tasti valgono subito, senza doverci fare clic.
  useEffect(() => panel.current?.focus(), []);

  return (
    <section ref={panel} aria-label={messages.title} tabIndex={-1} className="compose">
      {content.kind === 'ready' && content.value.kind === 'text' && status !== null ? (
        <Composer
          path={path}
          content={content.value}
          status={status}
          panel={panel}
          onResolved={onResolved}
        />
      ) : (
        <>
          <EditorHeader path={path} />
          {content.kind === 'loading' && (
            <p className="appear-late p-4 text-muted">{messages.loading}</p>
          )}
          {content.kind === 'failed' && (
            <div className="p-4">
              <FailureNotice failure={content.failure} />
            </div>
          )}
          {content.kind === 'ready' && content.value.kind === 'whole' && status !== null && (
            <WholeChoice
              path={path}
              reason={content.value.reason}
              status={status}
              onResolved={onResolved}
            />
          )}
        </>
      )}
    </section>
  );
}

/** Si rilegge a ogni novità: il file può averlo salvato un altro programma. */
function useConflict(path: string) {
  const { transport, repository } = useWorkspace();
  const refreshes = useWorkspaceState((state) => state.refreshes);
  const load = useMemo(
    () => createReader(transport, repository.id, path),
    [transport, repository, path],
  );
  return useLoaded(load, { subject: path, version: refreshes });
}

/** Se le versioni sono ancora quelle restano anche gli stessi pezzi, e non si ridisegna nulla. */
function createReader(transport: Transport, repository: string, path: string) {
  let known: readonly ConflictPart[] | null = null;
  return async (): Promise<Result<OutputOf<'conflict.read'>>> => {
    const result = await transport.call('conflict.read', { repository, path });
    if (result.ok === false || result.value.kind === 'whole') {
      return result;
    }
    const parts =
      known !== null && isSame(known, result.value.parts) === true ? known : result.value.parts;
    known = parts;
    return { ok: true, value: { ...result.value, parts } };
  };
}

/** Risolto un file si passa al prossimo, senza tornare all'elenco. Se è ancora in conflitto si resta lì. */
function useNextConflict(path: string): () => void {
  const { store } = useWorkspace();
  const actions = useActions();
  return () => {
    const { status } = store.state.getState();
    if (status?.kind !== 'ready') {
      return;
    }
    const left = status.value.conflicted.map((file) => file.path).sort();
    if (left.includes(path) === true) {
      return;
    }
    const next = left.find((other) => other > path) ?? left[0];
    if (next === undefined) {
      actions.closeFile();
    } else {
      actions.openConflict(next);
    }
  };
}
