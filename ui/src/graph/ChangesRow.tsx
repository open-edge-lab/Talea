import { useMessages } from '../i18n/language';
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
  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: la tastiera è gestita dall'elenco che la contiene
    <div
      role="option"
      id={graphRowId(0)}
      aria-selected={props.isSelected}
      tabIndex={-1}
      className={`graph-row graph-item top-0 ${count === 0 ? 'text-muted' : 'font-semibold'}`}
      onClick={() => props.onSelect(0)}
    >
      <span />
      <span />
      <span>{count !== null && messages.graph.changes(count)}</span>
    </div>
  );
}
