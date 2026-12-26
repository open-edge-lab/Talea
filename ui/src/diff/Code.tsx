import { memo, type RefObject, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { useStore } from 'zustand';
import { createStore } from 'zustand/vanilla';
import type { FileDifference } from '../generated/api';
import { useMessages } from '../i18n/language';
import { ChangedRows } from './BlockCommands';
import { type Block, type ChangedBlock, foldSame } from './blocks';
import { keysOf } from './choice';
import { ChoosingContext } from './choosing';
import type { SideColors } from './colors';
import type { DifferenceLayout } from './DifferenceView';
import { Line } from './Line';
import { type LineRow, rowsOf } from './line-rows';
import { useColors } from './use-colors';

/** Righe disegnate insieme: il browser salta il lavoro per i gruppi fuori dallo schermo. */
const CHUNK_ROWS = 100;
/** Fino a qui la pagina contiene tutto, così funziona anche la ricerca del browser. */
const MOST_ROWS_AT_ONCE = 5000;
const LINE_HEIGHT = 21;

/** Righe di un file, con quelle uguali e lontane dalle modifiche nascoste a richiesta. */
export function Code(props: {
  readonly difference: Extract<FileDifference, { kind: 'text' }>;
  readonly blocks: readonly Block[];
  readonly path: string;
  readonly layout: DifferenceLayout;
}) {
  const { difference, blocks, path, layout } = props;
  const { parts, oldEndsWithNewline, newEndsWithNewline } = difference;
  const { difference: messages } = useMessages();
  const [expanded, setExpanded] = useState<ReadonlySet<number>>(new Set());
  const viewport = useRef<HTMLDivElement>(null);
  const colors = useColors(parts, path);
  const chunks = useMemo(() => {
    const rows = rowsOf(foldSame(blocks, expanded), layout === 'side_by_side');
    return Array.from({ length: Math.ceil(rows.length / CHUNK_ROWS) }, (_, index) =>
      rows.slice(index * CHUNK_ROWS, (index + 1) * CHUNK_ROWS),
    );
  }, [blocks, expanded, layout]);
  const isHuge = chunks.length * CHUNK_ROWS > MOST_ROWS_AT_ONCE;
  const expand = useMemo(
    () => (key: number) => setExpanded((previous) => new Set(previous).add(key)),
    [],
  );
  const isChoosing = useIsChoosing();
  return (
    <div ref={viewport} className="code" data-layout={layout} data-choosing={isChoosing}>
      <div className="code-content">
        {chunks.map((rows, index) => (
          <Chunk
            // biome-ignore lint/suspicious/noArrayIndexKey: i gruppi non cambiano mai posto
            key={index}
            rows={rows}
            colors={colors}
            layout={layout}
            viewport={viewport}
            isLazy={isHuge}
            onExpand={expand}
          />
        ))}
        {(oldEndsWithNewline === false || newEndsWithNewline === false) && (
          <p className="px-4 py-2 font-sans text-muted">{messages.noFinalNewline}</p>
        )}
      </div>
    </div>
  );
}

const NOTHING_CHOSEN = createStore(() => ({ chosen: new Set() }));

/** Vero se ci sono righe scelte: allora i comandi dei blocchi lasciano il posto alla barra in basso. */
function useIsChoosing(): boolean {
  const choosing = useContext(ChoosingContext);
  return useStore(choosing?.state ?? NOTHING_CHOSEN, ({ chosen }) => chosen.size > 0);
}

const Chunk = memo(function Chunk(props: {
  readonly rows: readonly LineRow[];
  readonly colors: SideColors;
  readonly layout: DifferenceLayout;
  readonly viewport: RefObject<HTMLElement | null>;
  readonly isLazy: boolean;
  readonly onExpand: (key: number) => void;
}) {
  const { rows, colors, layout, viewport, isLazy, onExpand } = props;
  const element = useRef<HTMLDivElement>(null);
  const isNear = useIsNear(element, viewport);
  const isDrawn = isLazy === false || isNear === true;
  const height = rows.length * LINE_HEIGHT;
  return (
    <div
      ref={element}
      className="code-chunk"
      style={isDrawn === true ? { containIntrinsicSize: `auto ${height}px` } : { height }}
    >
      {isDrawn === true &&
        groupByBlock(rows).map(({ block, rows: together }, group) => {
          const lines = together.map((row, index) => (
            <Line
              // biome-ignore lint/suspicious/noArrayIndexKey: le righe di un gruppo non cambiano posto
              key={index}
              row={row}
              colors={colors}
              layout={layout}
              onExpand={onExpand}
            />
          ));
          return block === null ? (
            lines
          ) : (
            // biome-ignore lint/suspicious/noArrayIndexKey: le modifiche di un gruppo non cambiano posto
            <ChangedRows key={group} lines={keysOf(block)}>
              {lines}
            </ChangedRows>
          );
        })}
    </div>
  );
});

interface RowGroup {
  /** Manca per le righe uguali. */
  readonly block: ChangedBlock | null;
  readonly rows: LineRow[];
}

/** Riunisce le righe della stessa modifica. */
function groupByBlock(rows: readonly LineRow[]): readonly RowGroup[] {
  const groups: RowGroup[] = [];
  for (const row of rows) {
    const block = row.kind === 'changed' ? row.block : null;
    const last = groups.at(-1);
    if (last !== undefined && last.block === block) {
      last.rows.push(row);
    } else {
      groups.push({ block, rows: [row] });
    }
  }
  return groups;
}

/** Vero mentre l'elemento è nello schermo o poco oltre. */
function useIsNear(
  element: RefObject<HTMLElement | null>,
  viewport: RefObject<HTMLElement | null>,
): boolean {
  const [isNear, setIsNear] = useState(false);
  useEffect(() => {
    if (element.current === null) {
      return;
    }
    const observer = new IntersectionObserver(
      ([entry]) => setIsNear(entry?.isIntersecting === true),
      { root: viewport.current, rootMargin: '1500px 0px' },
    );
    observer.observe(element.current);
    return () => observer.disconnect();
  }, [element, viewport]);
  return isNear;
}
