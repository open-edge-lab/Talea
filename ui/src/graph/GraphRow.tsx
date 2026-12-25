import { memo } from 'react';
import { Highlighted } from '../components/Highlighted';
import { Icon } from '../components/Icon';
import { ShortenedName } from '../components/ShortenedName';
import type { HistoryRow } from '../generated/api';
import { useMessages } from '../i18n/language';
import { ROW_HEIGHT } from './geometry';
import type { GraphLabel } from './labels';

const SHORT_ID = 7;
/** Come in git: con meno cifre, quasi ogni parola sarebbe l'inizio di qualche SHA. */
const SHORTEST_ID_SEARCH = 4;

interface GraphRowProps {
  /** Posizione nell'elenco, contando anche la riga delle modifiche locali. */
  readonly index: number;
  readonly row: HistoryRow;
  readonly labels: readonly GraphLabel[];
  readonly isSelected: boolean;
  readonly isDimmed: boolean;
  /** Parole cercate, da evidenziare nei testi. */
  readonly words: readonly string[];
  readonly now: Date;
  readonly onSelect: (index: number) => void;
}

export const GraphRow = memo(function GraphRow(props: GraphRowProps) {
  const { index, row, labels, isDimmed, now } = props;
  const messages = useMessages();
  const words = isDimmed === true ? [] : props.words;
  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: la tastiera è gestita dall'elenco che la contiene
    <div
      role="option"
      id={graphRowId(index)}
      aria-selected={props.isSelected}
      tabIndex={-1}
      data-dimmed={isDimmed}
      className="graph-row graph-item"
      style={{ top: index * ROW_HEIGHT }}
      onClick={() => props.onSelect(index)}
    >
      <Labels labels={labels} lane={row.color} />
      <span />
      <span className={row.kind === 'merge' ? 'text-muted' : undefined}>
        <Highlighted text={row.subject} words={words} />
      </span>
      <span className="graph-detail graph-author">
        <Highlighted text={row.author} words={words} />
      </span>
      <span className="graph-detail graph-date" title={messages.dates.full(row.committedAt)}>
        {messages.dates.short(row.committedAt, now)}
      </span>
      <span className="graph-detail graph-id font-mono text-[12.5px]">
        {row.kind !== 'stash' && (
          <Highlighted text={row.id.slice(0, SHORT_ID)} words={idWords(row.id, words)} />
        )}
      </span>
    </div>
  );
});

/** Parole cercate con cui comincia lo SHA. */
function idWords(id: string, words: readonly string[]): readonly string[] {
  return words
    .filter((word) => word.length >= SHORTEST_ID_SEARCH && id.startsWith(word.toLowerCase()))
    .map((word) => word.slice(0, SHORT_ID));
}

export function graphRowId(index: number): string {
  return `graph-row-${index}`;
}

function Labels(props: { readonly labels: readonly GraphLabel[]; readonly lane: number }) {
  const messages = useMessages();
  const [first, ...others] = props.labels;
  if (first === undefined) {
    return <span />;
  }
  return (
    <span className="graph-labels" title={props.labels.map(({ name }) => name).join('\n')}>
      {others.length > 0 && (
        <span className="shrink-0 px-1.5 text-xs text-muted">+{others.length}</span>
      )}
      <span
        className="graph-label"
        data-kind={first.kind}
        data-current={first.isCurrent}
        data-lane={first.kind === 'tag' ? undefined : props.lane}
      >
        <Icon name={first.kind} />
        {first.isAlsoRemote === true && <Icon name="remote" />}
        <span className="sr-only">{messages.graph.labelKinds[first.kind]}</span>
        <ShortenedName name={first.name} />
      </span>
    </span>
  );
}
