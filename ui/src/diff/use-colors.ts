import { useEffect, useMemo, useState } from 'react';
import type { DifferencePart } from '../generated/api';
import { colorsOf } from './coloring';
import { NO_COLORS, type SideColors } from './colors';

/** Oltre questa dimensione i colori costerebbero più di quanto aiutino. */
const LARGEST_CHARACTERS = 1_200_000;

const NOT_COLORED: SideColors = { before: NO_COLORS, after: NO_COLORS };

/** Due versioni di un file, riga per riga. */
export interface SideTexts {
  readonly before: readonly string[];
  readonly after: readonly string[];
}

export function useColors(parts: readonly DifferencePart[], path: string): SideColors {
  const texts = useMemo(
    () => ({ before: without(parts, 'added'), after: without(parts, 'removed') }),
    [parts],
  );
  return useTextColors(texts, path);
}

/** Colora il codice dopo averlo mostrato: il testo si legge subito, i colori seguono. */
export function useTextColors(texts: SideTexts, path: string): SideColors {
  const [colored, setColored] = useState<{
    readonly texts: SideTexts;
    readonly colors: SideColors;
  } | null>(null);

  useEffect(() => {
    if (charactersOf(texts.before) + charactersOf(texts.after) > LARGEST_CHARACTERS) {
      return;
    }
    const stop = new AbortController();
    const run = async () => {
      const colors = await colorsOf({ path, ...texts }, stop.signal);
      if (colors !== null) {
        setColored({ texts, colors });
      }
    };
    void run();
    return () => stop.abort();
  }, [texts, path]);

  return colored?.texts === texts ? colored.colors : NOT_COLORED;
}

/** Righe di una delle due versioni del file. */
function without(
  parts: readonly DifferencePart[],
  excluded: DifferencePart['kind'],
): readonly string[] {
  return parts.flatMap(({ kind, lines }) => (kind === excluded ? [] : lines));
}

function charactersOf(lines: readonly string[]): number {
  return lines.reduce((sum, line) => sum + line.length, 0);
}
