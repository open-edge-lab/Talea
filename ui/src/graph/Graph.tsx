import { type KeyboardEvent, useEffect, useMemo, useRef } from 'react';
import { FailureNotice } from '../components/FailureNotice';
import { useNow } from '../components/use-now';
import { rowsIn, useVisibleRows } from '../components/use-visible-rows';
import { isReading } from '../history/history-store';
import { useMessages } from '../i18n/language';
import { useMenu } from '../menus/MenuProvider';
import { useActions, useHistoryState, useWorkspace, useWorkspaceState } from '../workspace/context';
import type { Selection } from '../workspace/workspace-state';
import { ChangesRow } from './ChangesRow';
import { GraphCanvas } from './GraphCanvas';
import { GraphRow, graphRowId } from './GraphRow';
import { laneGeometry, ROW_HEIGHT } from './geometry';
import type { GraphLabel } from './labels';
import { useChangesRow, useLabels, useSearchMarks } from './use-graph-data';
import { useReveal } from './use-reveal';
import { useScene } from './use-scene';
import { useSteadyScroll } from './use-steady-scroll';

const NO_LABELS: readonly GraphLabel[] = [];

/** Storia del repository, con una riga in cima per le modifiche locali. */
export function Graph(props: {
  /** Un file aperto copre il grafo: quando si chiude la tastiera torna qui. */
  readonly isCovered: boolean;
}) {
  const { isCovered } = props;
  const { store } = useWorkspace();
  const actions = useActions();
  const messages = useMessages();
  const now = useNow();
  const openMenu = useMenu();
  const viewport = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const history = useHistoryState((state) => state);
  const selection = useWorkspaceState((state) => state.selection);
  const changes = useChangesRow();
  const labels = useLabels();
  const { words, matching } = useSearchMarks();

  // L'elenco comincia con le modifiche locali: le righe della storia seguono.
  const offset = changes === null ? 0 : 1;
  const count = history.rowCount + offset;
  const range = useVisibleRows(viewport, list, { count, rowHeight: ROW_HEIGHT });
  const { first, last } = range;
  const geometry = useMemo(() => laneGeometry(history.laneCount), [history.laneCount]);
  const { rows, scene } = useScene(viewport, {
    first,
    last,
    offset,
    changes,
    labels,
    matching,
    geometry,
  });
  const selected = indexOf(selection, offset);

  // Dopo uno spostamento le righe in vista sono altre, anche se l'intervallo è lo stesso.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `shift` serve proprio a chiederle di nuovo
  useEffect(() => {
    store.history.need(first - offset, last - offset);
  }, [store, first, last, offset, history.shift]);
  useSteadyScroll(viewport, offset);
  useReveal(viewport, selected);
  useEffect(() => {
    if (isCovered === false) {
      viewport.current?.focus({ preventScroll: true });
    }
  }, [isCovered]);

  const select = useMemo(
    () => (index: number) => {
      if (index < offset) {
        actions.selectChanges();
      } else {
        void actions.selectRow(index - offset);
      }
    },
    [actions, offset],
  );

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'Enter') {
      void actions.openFirstFile();
      return;
    }
    const page = Math.max(1, Math.floor((viewport.current?.clientHeight ?? 0) / ROW_HEIGHT) - 2);
    const target = moveSelection(event.key, selected ?? 0, page, count);
    if (target !== null) {
      event.preventDefault();
      select(target);
    }
  };

  return (
    <div
      ref={viewport}
      role="listbox"
      tabIndex={0}
      aria-label={messages.graph.title}
      aria-activedescendant={selected === null ? undefined : graphRowId(selected)}
      aria-busy={isReading(history)}
      onKeyDown={onKeyDown}
      onContextMenu={(event) => {
        // Dalla tastiera il menu riguarda la riga scelta, che non ha mai il fuoco.
        const isOnRow = event.target !== event.currentTarget;
        const chosen = rows[(selected ?? -1) - first]?.row;
        if (isOnRow === false && chosen !== undefined) {
          event.preventDefault();
          const { id: commit, subject } = chosen;
          openMenu(event, { kind: 'commit', commit, subject });
        }
      }}
      className="graph"
      style={{ '--graph-width': `${geometry.width}px` }}
    >
      <Heading />
      {history.failure !== null && (
        <div className="p-4">
          <FailureNotice failure={history.failure} />
        </div>
      )}
      {count === 0 && history.isComplete === true && <Empty />}
      <div ref={list} className="relative" style={{ height: count * ROW_HEIGHT }}>
        {scene !== null && <GraphCanvas scene={scene} first={first} />}
        {changes !== null && first === 0 && (
          <ChangesRow count={changes.count} isSelected={selected === 0} onSelect={select} />
        )}
        {rowsIn(range).map((index) => {
          const drawn = rows[index - first] ?? null;
          return (
            drawn !== null && (
              <GraphRow
                key={index}
                index={index}
                row={drawn.row}
                labels={labels.get(drawn.row.id) ?? NO_LABELS}
                isSelected={index === selected}
                isDimmed={drawn.isDimmed}
                words={words}
                now={now}
                onSelect={select}
              />
            )
          );
        })}
      </div>
    </div>
  );
}

/** Posizione nell'elenco di ciò che è scelto, o `null` se la vista non lo mostra. */
function indexOf(selection: Selection, offset: number): number | null {
  if (selection.kind === 'changes' && offset > 0) {
    return 0;
  }
  return selection.kind === 'commit' && selection.row !== null ? selection.row + offset : null;
}

function Empty() {
  const { graph } = useMessages();
  const isSearching = useWorkspaceState((state) => state.query !== null);
  return (
    <p className="p-4 text-muted">{isSearching === true ? graph.noMatches : graph.noCommits}</p>
  );
}

function Heading() {
  const messages = useMessages();
  const { columns } = messages.graph;
  return (
    <div className="graph-row graph-heading" aria-hidden="true">
      <span className="pr-2 pl-3.5">{columns.references}</span>
      <span>{columns.graph}</span>
      <span>{columns.message}</span>
      <span className="graph-detail graph-author">{columns.author}</span>
      <span className="graph-detail graph-date">{columns.date}</span>
      <span className="graph-detail graph-id">SHA</span>
    </div>
  );
}

/** Riga raggiunta da un tasto, o `null` se quel tasto non sposta la selezione. */
function moveSelection(key: string, from: number, page: number, count: number): number | null {
  const targets: Readonly<Record<string, number>> = {
    ArrowDown: from + 1,
    ArrowUp: from - 1,
    PageDown: from + page,
    PageUp: from - page,
    Home: 0,
    End: count - 1,
  };
  const target = targets[key];
  return target === undefined || count === 0 ? null : Math.min(count - 1, Math.max(0, target));
}
