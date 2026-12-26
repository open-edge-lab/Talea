import { useMessages } from '../i18n/language';
import { useWorkspaceState } from '../workspace/context';
import { graphRowId } from './GraphRow';

/** Prima riga del grafo: ciò che non è ancora in un commit. */
export function ChangesRow(props: {
  /** `null` finché non si sa: la riga occupa già il suo posto, vuota. */
  readonly count: number | null;
  readonly isSelected: boolean;
  readonly onSelect: (index: number) => void;
}) {
  const { count } = props;
  const messages = useMessages();
  const { paused: words } = messages.changing;
  const status = useWorkspaceState((state) =>
    state.status?.kind === 'ready' ? state.status.value : null,
  );
  const paused = status?.paused ?? null;
  const left = status?.conflicted.length ?? 0;
  const text =
    paused === null
      ? messages.graph.changes(count ?? 0)
      : `${words.title(paused)} ${words.left(left)}`;
  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: la tastiera è gestita dall'elenco che la contiene
    <div
      role="option"
      id={graphRowId(0)}
      aria-selected={props.isSelected}
      tabIndex={-1}
      className={`graph-row graph-item top-0 ${
        count === 0 && paused === null ? 'text-muted' : 'font-semibold'
      }`}
      onClick={() => props.onSelect(0)}
    >
      <span />
      <span />
      {/* Nessuno ha ancora firmato queste modifiche: il testo può prendersi anche le altre colonne. */}
      <span className="col-[3/-1]">{count !== null && text}</span>
    </div>
  );
}
