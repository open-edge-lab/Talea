import { type RefObject, useLayoutEffect, useMemo, useState } from 'react';
import type { CommitId } from '../generated/api';
import { rowAt } from '../history/history-store';
import { useTheme } from '../theme';
import { useHistoryState } from '../workspace/context';
import { type GraphColors, readColors } from './colors';
import type { DrawnRow, Scene } from './draw';
import type { LaneGeometry } from './geometry';
import type { Changes } from './use-graph-data';

interface SceneOptions {
  /** Prima e ultima riga dell'elenco da disegnare. */
  readonly first: number;
  readonly last: number;
  /** Righe dell'elenco che precedono la storia. */
  readonly offset: number;
  readonly changes: Changes | null;
  readonly labels: ReadonlyMap<CommitId, unknown>;
  /** Righe della storia trovate dalla ricerca in corso, o `null`. */
  readonly matching: ReadonlySet<number> | null;
  readonly geometry: LaneGeometry;
}

/** Righe da disegnare e ciò che serve al canvas; la scena manca finché non si conoscono i colori. */
export function useScene(viewport: RefObject<HTMLElement | null>, options: SceneOptions) {
  const { first, last, offset, changes, labels, matching, geometry } = options;
  const history = useHistoryState((state) => state);
  const colors = useGraphColors(viewport);

  const rows = useMemo(
    () =>
      Array.from({ length: Math.max(0, last - first + 1) }, (_, position): DrawnRow | null => {
        const index = first + position - offset;
        const row = index < 0 ? null : rowAt(history, index);
        return (
          row && {
            row,
            isHead: index === history.headRow,
            hasLabel: labels.has(row.id),
            isDimmed: matching !== null && matching.has(index) === false,
          }
        );
      }),
    [first, last, offset, history, labels, matching],
  );

  const scene = useMemo((): Scene | null => {
    if (colors === null) {
      return null;
    }
    const hasChanges = changes !== null && changes.count !== null && changes.count > 0;
    // Se il commit di partenza non è ancora arrivato, la linea scende fino all'ultima riga.
    const end = (changes?.headRow ?? last) + offset;
    return {
      rows,
      changes: hasChanges === true && end >= first ? { from: -first, to: end - first } : null,
      isSearching: matching !== null,
      colors,
      geometry,
    };
  }, [rows, changes, first, last, offset, matching, colors, geometry]);

  return { rows, scene };
}

function useGraphColors(viewport: RefObject<HTMLElement | null>): GraphColors | null {
  const theme = useTheme();
  const [colors, setColors] = useState<GraphColors | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: i colori vanno riletti quando cambia il tema
  useLayoutEffect(() => {
    if (viewport.current !== null) {
      setColors(readColors(viewport.current));
    }
  }, [viewport, theme]);
  return colors;
}
