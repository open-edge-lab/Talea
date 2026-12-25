import { useMessages } from '../i18n/language';
import { graphRowId } from './GraphRow';

/** Prima riga del grafo: ciò che non è ancora in un commit. */
export function ChangesRow(props: {
  readonly count: number;
  readonly isSelected: boolean;
  readonly onSelect: (index: number) => void;
}) {
  const messages = useMessages();
  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: la tastiera è gestita dall'elenco che la contiene
    <div
      role="option"
      id={graphRowId(0)}
      aria-selected={props.isSelected}
      tabIndex={-1}
      className="graph-row graph-item top-0 font-semibold"
      onClick={() => props.onSelect(0)}
    >
      <span />
      <span />
      <span>{messages.graph.changes(props.count)}</span>
    </div>
  );
}
