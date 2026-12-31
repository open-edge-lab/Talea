import { useEffect, useRef } from 'react';
import { FailureNotice } from '../components/FailureNotice';
import { useMessages } from '../i18n/language';
import { useActions, useWorkspace } from '../workspace/context';
import { Composer } from './Composer';
import { EditorHeader } from './EditorHeader';
import { useConflict, useConflictStatus } from './use-conflict';
import { WholeChoice } from './WholeChoice';

/** Un file in conflitto: le due versioni, e che cosa ne esce. Sta al posto del grafo finché non si torna indietro. */
export function ConflictEditor(props: { readonly path: string }) {
  const { path } = props;
  const { conflictEditor: messages } = useMessages();
  const panel = useRef<HTMLElement>(null);
  const conflict = useConflict(path);
  const { status, isGone } = useConflictStatus(path);
  const onResolved = useNextConflict(path);
  const { content, failure } = conflict;

  // Così i tasti valgono subito, senza doverci fare clic.
  useEffect(() => panel.current?.focus(), []);

  return (
    <section ref={panel} aria-label={messages.title} tabIndex={-1} className="compose">
      {content?.kind === 'text' && status !== null ? (
        <Composer
          // Con altre versioni si ricomincia: ciò che si sta scrivendo finirebbe in un pezzo che non c'entra.
          key={content.source}
          path={path}
          content={content}
          conflict={conflict}
          status={status}
          isGone={isGone}
          panel={panel}
          onResolved={onResolved}
        />
      ) : (
        <>
          <EditorHeader path={path} />
          {failure !== null && (
            <div className="p-4">
              <FailureNotice failure={failure} />
            </div>
          )}
          {content === null && failure === null && (
            <p className="appear-late p-4 text-muted">{messages.loading}</p>
          )}
          {content?.kind === 'whole' && status !== null && (
            <WholeChoice path={path} content={content} status={status} onResolved={onResolved} />
          )}
        </>
      )}
    </section>
  );
}

/** Risolto un file si passa al prossimo, senza tornare all'elenco. Se è ancora in conflitto si resta lì. */
function useNextConflict(path: string): () => void {
  const { store } = useWorkspace();
  const actions = useActions();
  return () => {
    const { status, opened } = store.state.getState();
    // Intanto l'utente può essere passato ad altro.
    const isStillHere = opened?.kind === 'conflict' && opened.path === path;
    if (status?.kind !== 'ready' || isStillHere === false) {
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
