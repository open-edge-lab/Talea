import { useEffect, useMemo, useState } from 'react';
import type { DifferencePart } from '../generated/api';
import { languageOf } from './languages';
import type { Token } from './pieces';

/** Oltre questa dimensione i colori farebbero aspettare più di quanto aiutino. */
const LARGEST_CHARACTERS = 600_000;

type LineTokens = readonly (readonly Token[])[];

/** Colori delle righe prima e dopo la modifica. Vuoti finché non sono pronti. */
export interface SideTokens {
  readonly before: LineTokens;
  readonly after: LineTokens;
}

const NO_TOKENS: SideTokens = { before: [], after: [] };

/** Colora il codice dopo averlo mostrato: il testo si legge subito, i colori seguono. */
export function useTokens(parts: readonly DifferencePart[], path: string): SideTokens {
  const [colored, setColored] = useState<{
    readonly parts: readonly DifferencePart[];
    readonly tokens: SideTokens;
  } | null>(null);
  const sides = useMemo(() => sidesOf(parts), [parts]);

  useEffect(() => {
    const load = languageOf(path);
    if (load === null || sides.characters > LARGEST_CHARACTERS) {
      return;
    }
    let isCurrent = true;
    const run = async () => {
      const [parser, { tokenize }] = await Promise.all([load(), import('./tokens')]);
      if (isCurrent === true) {
        const tokens = {
          before: tokenize(sides.before, parser),
          after: tokenize(sides.after, parser),
        };
        setColored({ parts, tokens });
      }
    };
    void run();
    return () => {
      isCurrent = false;
    };
  }, [parts, sides, path]);

  return colored?.parts === parts ? colored.tokens : NO_TOKENS;
}

/** I due file interi: l'analisi di un frammento sbaglierebbe, per esempio, dentro un commento. */
function sidesOf(parts: readonly DifferencePart[]) {
  const linesWithout = (excluded: DifferencePart['kind']) =>
    parts.flatMap(({ kind, lines }) => (kind === excluded ? [] : lines));
  const before = linesWithout('added');
  const after = linesWithout('removed');
  const characters = parts.reduce(
    (total, { lines }) => lines.reduce((sum, line) => sum + line.length, total),
    0,
  );
  return { before, after, characters };
}
