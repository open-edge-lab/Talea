import { createContext, type ReactNode, type RefObject, useContext, useRef } from 'react';
import { CodeText } from '../diff/CodeText';
import { type LineColors, tokensOf } from '../diff/colors';
import type { Token } from '../diff/pieces';
import { useIsNear } from '../diff/use-is-near';
import type { Range } from '../diff/words';
import { withoutEnding } from './draft';

/** Righe disegnate insieme: il browser salta il lavoro per i gruppi fuori dallo schermo. */
const CHUNK_LINES = 100;
const LINE_HEIGHT = 21;
const NO_CHANGES: readonly Range[] = [];

/** Righe di una versione, con i loro numeri. */
export function CodeLines(props: {
  readonly lines: readonly string[];
  /** Quante ne vengono prima, nella stessa versione. */
  readonly start: number;
  readonly colors: LineColors;
  /** Riga da cui prendere i colori, se nella versione da cui vengono ha un'altra posizione. */
  readonly firstColor?: number;
}) {
  const { lines, start, colors, firstColor = start } = props;
  return (
    <Chunks lines={lines}>
      {(line, index) => (
        <div key={index} className="compose-line">
          <NumberedText
            text={line}
            number={start + index}
            tokens={tokensOf(colors, firstColor + index)}
            words={NO_CHANGES}
          />
        </div>
      )}
    </Chunks>
  );
}

/** Numero e testo di una riga, che nella sua versione viene dopo altre `number`. */
export function NumberedText(props: {
  readonly text: string;
  readonly number: number;
  readonly tokens: readonly Token[];
  readonly words: readonly Range[];
}) {
  const { text, number, tokens, words } = props;
  return (
    <>
      <span className="code-number">{number + 1}</span>
      <span className="compose-text">
        <CodeText text={withoutEnding(text)} tokens={tokens} changes={words} />
      </span>
    </>
  );
}

/** Riquadro che scorre. */
export interface Pane {
  readonly viewport: RefObject<HTMLElement | null>;
  /** Vero se le righe sono troppe per disegnarle tutte: bastano quelle vicine a ciò che si vede. */
  readonly isLazy: boolean;
}

export const PaneContext = createContext<Pane>({ viewport: { current: null }, isLazy: false });

/** Divide le righe in gruppi, e le disegna con la posizione che hanno fra tutte. */
export function Chunks<T>(props: {
  readonly lines: readonly T[];
  readonly children: (line: T, index: number) => ReactNode;
}) {
  const { lines, children } = props;
  return Array.from({ length: Math.ceil(lines.length / CHUNK_LINES) }, (_, group) => {
    const first = group * CHUNK_LINES;
    const chunk = lines.slice(first, first + CHUNK_LINES);
    return (
      // biome-ignore lint/suspicious/noArrayIndexKey: i gruppi non cambiano posto
      <Chunk key={group} height={chunk.length * LINE_HEIGHT}>
        {() => chunk.map((line, index) => children(line, first + index))}
      </Chunk>
    );
  });
}

function Chunk(props: { readonly height: number; readonly children: () => ReactNode }) {
  const { height, children } = props;
  const { viewport, isLazy } = useContext(PaneContext);
  const element = useRef<HTMLDivElement>(null);
  const isNear = useIsNear(element, viewport);
  const isDrawn = isLazy === false || isNear === true;
  return (
    <div
      ref={element}
      className="code-chunk"
      style={isDrawn === true ? { containIntrinsicBlockSize: `auto ${height}px` } : { height }}
    >
      {isDrawn === true && children()}
    </div>
  );
}
