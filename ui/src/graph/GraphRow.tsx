import { memo } from 'react';
import { AuthorPicture } from '../accounts/AuthorPicture';
import { Highlighted } from '../components/Highlighted';
import { Icon } from '../components/Icon';
import { ShortenedName } from '../components/ShortenedName';
import type { CommitId, HistoryRow } from '../generated/api';
import { useMessages } from '../i18n/language';
import { useMenu } from '../menus/MenuProvider';
import type { MenuSubject } from '../menus/menu-subject';
import { useBranchDragging } from '../menus/use-branch-dragging';
import { useChanges, useWorkspaceState } from '../workspace/context';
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
  const openMenu = useMenu();
  const subject = useMenuSubject(row);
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
      onContextMenu={(event) => {
        event.preventDefault();
        openMenu(event, subject);
      }}
    >
      <Labels labels={labels} lane={row.color} commit={row.id} />
      <span />
      <span className={row.kind === 'merge' ? 'text-muted' : undefined}>
        <Highlighted text={row.subject} words={words} />
      </span>
      <span className="graph-detail graph-author" title={row.author}>
        {row.author !== '' && (
          <AuthorPicture name={row.author} email={row.authorEmail} commit={row.id} />
        )}
        <span className="truncate">
          <Highlighted text={row.author} words={words} />
        </span>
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

/** Uno stash nel grafo è un commit, ma ci si fanno cose diverse. */
function useMenuSubject({ id, kind, subject }: HistoryRow): MenuSubject {
  const message = useWorkspaceState(({ references }) =>
    kind === 'stash' && references.kind === 'ready'
      ? references.value.stashes.find(({ commit }) => commit === id)?.message
      : undefined,
  );
  return message === undefined
    ? { kind: 'commit', commit: id, subject }
    : { kind: 'stash', commit: id, message };
}

/** Parole cercate con cui comincia lo SHA. */
function idWords(id: string, words: readonly string[]): readonly string[] {
  return words
    .filter((word) => word.length >= SHORTEST_ID_SEARCH && id.startsWith(word.toLowerCase()))
    .map((word) => word.slice(0, SHORT_ID));
}

export function graphRowId(index: number): string {
  return `graph-row-${index}`;
}

function subjectOf(label: GraphLabel, commit: CommitId): MenuSubject {
  const { kind, name, remote, isCurrent } = label;
  if (remote !== null) {
    return { kind: 'remote_branch', remote, name, commit };
  }
  return kind === 'tag'
    ? { kind: 'tag', name, commit }
    : { kind: 'local_branch', name, commit, isCurrent };
}

/** L'etichetta più importante di un commit, e quante altre ne ha. */
function Labels(props: {
  readonly labels: readonly GraphLabel[];
  readonly lane: number;
  readonly commit: CommitId;
}) {
  const { labels, lane, commit } = props;
  const [first, ...others] = labels;
  if (first === undefined) {
    return <span />;
  }
  return (
    <span className="graph-labels" title={labels.map(({ name }) => name).join('\n')}>
      {others.length > 0 && (
        <span className="shrink-0 px-1.5 text-xs text-muted">+{others.length}</span>
      )}
      <Label label={first} lane={lane} commit={commit} />
    </span>
  );
}

function Label(props: {
  readonly label: GraphLabel;
  readonly lane: number;
  readonly commit: CommitId;
}) {
  const { label, lane, commit } = props;
  const messages = useMessages();
  const openMenu = useMenu();
  const changes = useChanges();
  const subject = subjectOf(label, commit);
  const dragging = useBranchDragging(subject);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: le stesse azioni sono nel pannello dei riferimenti
    <span
      className="graph-label"
      data-kind={label.kind}
      data-current={label.isCurrent}
      data-lane={label.kind === 'tag' ? undefined : lane}
      {...dragging}
      onContextMenu={(event) => {
        event.preventDefault();
        event.stopPropagation();
        openMenu(event, subject);
      }}
      onDoubleClick={() => {
        if (label.remote !== null) {
          void changes.switchToRemote(label.remote, label.name);
        } else if (label.kind === 'local' && label.isCurrent === false) {
          void changes.switchTo(label.name);
        }
      }}
    >
      <Icon name={label.kind} />
      {label.isAlsoRemote === true && <Icon name="remote" />}
      <span className="sr-only">{messages.graph.labelKinds[label.kind]}</span>
      <ShortenedName name={label.name} />
    </span>
  );
}
