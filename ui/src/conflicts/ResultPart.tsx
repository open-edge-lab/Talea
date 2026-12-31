import { memo, useMemo } from 'react';
import type { LineColors, SideColors } from '../diff/colors';
import { useMessages } from '../i18n/language';
import type { Sides } from '../paused/sides';
import { CodeLines } from './CodeLines';
import type { Caret } from './caret';
import { type Decision, resultOf } from './draft';
import { ResultField } from './ResultField';
import type { Fold, Section } from './sections';
import { FoldedLines } from './Versions';

/** Un pezzo del risultato, in cui si può scrivere. */
export const ResultPart = memo(function ResultPart(props: {
  readonly section: Section;
  readonly names: Sides;
  readonly index: number;
  readonly decision: Decision | undefined;
  /** Quante righe del risultato vengono prima. */
  readonly start: number;
  readonly fold: Fold | null;
  /** Numero dello scontro, a partire da 1. `null` se non lo è. */
  readonly clash: number | null;
  readonly isCurrent: boolean;
  readonly colors: SideColors;
  /** Dove va il cursore, se deve finire in questo pezzo. */
  readonly caret: Caret | null;
  readonly onWrite: (index: number, text: string, at: number) => void;
  readonly onExpand: (index: number, caret?: Caret) => void;
  readonly onLeave: (index: number, step: 1 | -1, column: number) => boolean;
  /** Ci si è messi a scriverci. */
  readonly onEnter: (index: number) => void;
}) {
  const { section, names, index, decision, start, fold, clash, isCurrent, colors } = props;
  const { caret, onWrite, onExpand, onLeave, onEnter } = props;
  const { part } = section;
  const { conflictEditor: messages } = useMessages();
  const lines = useMemo(() => resultOf(part, decision), [part, decision]);
  const isOpen = part.kind === 'clash' && decision === undefined;
  const context = (from: number, to: number) => (
    <Context
      lines={lines.slice(from, to).map(({ text }) => text)}
      from={from}
      start={start + from}
      colors={colors.before}
      firstColor={section.starts.ours + from}
      onOpen={(place) => onExpand(index, place)}
    />
  );
  return (
    <div
      className="compose-result"
      data-part={index}
      data-kind={part.kind}
      data-open={isOpen}
      data-current={isCurrent}
    >
      {fold === null || part.kind !== 'same' ? (
        <ResultField
          lines={lines}
          start={start}
          section={section}
          colors={colors}
          label={clash === null ? messages.resultFrom(start + 1) : messages.resultOfClash(clash)}
          description={part.kind === 'joined' ? messages.onlyIn(names[part.from]) : undefined}
          hint={isOpen === true ? messages.undecided : messages.noLines}
          caret={caret}
          onWrite={(text, at) => onWrite(index, text, at)}
          onLeave={(step, column) => onLeave(index, step, column)}
          onEnter={() => onEnter(index)}
        />
      ) : (
        <>
          {context(0, fold.from)}
          <FoldedLines count={fold.to - fold.from} onExpand={() => onExpand(index)} />
          {context(fold.to, part.lines.length)}
        </>
      )}
    </div>
  );
});

/** Righe vicine a ciò che è cambiato. Un clic su una apre tutto il pezzo, con il cursore lì. */
function Context(props: {
  readonly lines: readonly string[];
  /** Quante righe dello stesso pezzo vengono prima. */
  readonly from: number;
  readonly start: number;
  readonly colors: LineColors;
  readonly firstColor: number;
  readonly onOpen: (caret: Caret) => void;
}) {
  const { lines, from, start, colors, firstColor, onOpen } = props;
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: da tastiera si apre con il pulsante accanto
    // biome-ignore lint/a11y/useKeyWithClickEvents: come sopra
    <div
      className="cursor-text"
      onClick={({ target }) => onOpen({ line: from + positionOf(target), column: 0 })}
    >
      <CodeLines lines={lines} start={start} colors={colors} firstColor={firstColor} />
    </div>
  );
}

/** Posizione della riga su cui si è fatto clic, nel suo gruppo. */
function positionOf(target: EventTarget): number {
  const line = target instanceof Element ? target.closest('.compose-line') : null;
  return line === null ? 0 : [...(line.parentElement?.children ?? [])].indexOf(line);
}
