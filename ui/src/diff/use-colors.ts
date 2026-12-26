import { useEffect, useState } from 'react';
import type { DifferencePart } from '../generated/api';
import { colorsOf } from './coloring';
import { NO_COLORS, type SideColors } from './colors';

/** Oltre questa dimensione i colori costerebbero più di quanto aiutino. */
const LARGEST_CHARACTERS = 600_000;

const NOT_COLORED: SideColors = { before: NO_COLORS, after: NO_COLORS };

/** Colora il codice dopo averlo mostrato: il testo si legge subito, i colori seguono. */
export function useColors(parts: readonly DifferencePart[], path: string): SideColors {
  const [colored, setColored] = useState<{
    readonly parts: readonly DifferencePart[];
    readonly colors: SideColors;
  } | null>(null);

  useEffect(() => {
    if (charactersOf(parts) > LARGEST_CHARACTERS) {
      return;
    }
    const stop = new AbortController();
    const run = async () => {
      const request = { path, before: without(parts, 'added'), after: without(parts, 'removed') };
      const colors = await colorsOf(request, stop.signal);
      if (colors !== null) {
        setColored({ parts, colors });
      }
    };
    void run();
    return () => stop.abort();
  }, [parts, path]);

  return colored?.parts === parts ? colored.colors : NOT_COLORED;
}

/** Righe di una delle due versioni del file. */
function without(
  parts: readonly DifferencePart[],
  excluded: DifferencePart['kind'],
): readonly string[] {
  return parts.flatMap(({ kind, lines }) => (kind === excluded ? [] : lines));
}

function charactersOf(parts: readonly DifferencePart[]): number {
  return parts.reduce(
    (total, { lines }) => lines.reduce((sum, line) => sum + line.length, total),
    0,
  );
}
