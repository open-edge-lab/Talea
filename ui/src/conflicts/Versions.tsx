import { type KeyboardEvent, memo } from 'react';
import { Icon } from '../components/Icon';
import { NO_COLORS, type SideColors, tokensOf } from '../diff/colors';
import type { ConflictSide } from '../generated/api';
import { useMessages } from '../i18n/language';
import { Chunks, CodeLines, NumberedText } from './CodeLines';
import {
  type Clash,
  type Decision,
  hasSameLines,
  isNoneTaken,
  isWholeTaken,
  takenFrom,
} from './draft';
import { type TakenLine, versionsOf } from './lines';
import type { Fold, Section } from './sections';

export const SIDES = ['ours', 'theirs'] as const;

/** Che cosa si può fare su uno scontro. */
export interface ClashActions {
  readonly toggleSide: (index: number, part: Clash, side: ConflictSide) => void;
  readonly toggleLine: (index: number, part: Clash, line: TakenLine) => void;
  /** Non tiene né le une né le altre. */
  readonly toggleNone: (index: number) => void;
}

interface VersionsPartProps {
  readonly section: Section;
  readonly index: number;
  readonly decision: Decision | undefined;
  readonly fold: Fold | null;
  readonly isCurrent: boolean;
  readonly colors: SideColors;
  readonly actions: ClashActions;
  readonly onExpand: (index: number) => void;
}

/** Un pezzo delle due versioni, una accanto all'altra. */
export const VersionsPart = memo(function VersionsPart(props: VersionsPartProps) {
  const { section, index, decision, fold, isCurrent, colors, actions, onExpand } = props;
  const { part } = section;
  return (
    <div className="compose-part" data-part={index} data-kind={part.kind} data-current={isCurrent}>
      {part.kind === 'clash' ? (
        <>
          <ClashHead part={part} index={index} decision={decision} actions={actions} />
          <div className="compose-pair">
            {SIDES.map((side) => (
              <ClashSide
                key={side}
                section={section}
                part={part}
                index={index}
                decision={decision}
                side={side}
                colors={side === 'ours' ? colors.before : colors.after}
                actions={actions}
              />
            ))}
          </div>
        </>
      ) : fold === null ? (
        <PlainLines section={section} colors={colors} />
      ) : (
        <>
          <PlainLines section={section} colors={colors} to={fold.from} />
          <FoldedLines count={fold.to - fold.from} onExpand={() => onExpand(index)} />
          <PlainLines section={section} colors={colors} from={fold.to} />
        </>
      )}
    </div>
  );
}, isSamePart);

/** Qui conta solo quali righe si sono prese: a ogni tasto premuto nel risultato non cambia nulla. */
function isSamePart(one: VersionsPartProps, other: VersionsPartProps): boolean {
  const { decision, ...rest } = one;
  const names = Object.keys(rest) as (keyof typeof rest)[];
  return names.every((name) => one[name] === other[name]) && hasSameLines(decision, other.decision);
}

/** Righe su cui non c'è nulla da decidere: tutte, o solo un tratto. */
function PlainLines(props: {
  readonly section: Section;
  readonly colors: SideColors;
  readonly from?: number;
  readonly to?: number;
}) {
  const { section, colors, from = 0, to } = props;
  const { part, starts } = section;
  const versions = versionsOf(part);
  return (
    <div className="compose-pair">
      {SIDES.map((side) => (
        <div
          key={side}
          className="compose-version"
          data-side={side}
          data-joined={part.kind === 'joined' && part.from === side}
        >
          <CodeLines
            lines={versions[side].slice(from, to)}
            start={starts[side] + from}
            colors={side === 'ours' ? colors.before : colors.after}
          />
        </div>
      ))}
    </div>
  );
}

export function FoldedLines(props: { readonly count: number; readonly onExpand: () => void }) {
  const { difference } = useMessages();
  return (
    <button type="button" className="code-fold" onClick={props.onExpand}>
      <Icon name="unfold" />
      {difference.expand(props.count)}
    </button>
  );
}

/** Le righe di una parte in uno scontro: si prendono tutte insieme, o una alla volta. */
function ClashSide(props: {
  readonly section: Section;
  readonly part: Clash;
  readonly index: number;
  readonly decision: Decision | undefined;
  readonly side: ConflictSide;
  readonly colors: SideColors['before'];
  readonly actions: ClashActions;
}) {
  const { section, part, index, decision, side, colors, actions } = props;
  const { conflictEditor: messages } = useMessages();
  const lines = part[side];
  const taken = takenFrom(decision, side);
  return (
    <div className="compose-version" data-side={side}>
      <label className="compose-take">
        <input
          type="checkbox"
          checked={isWholeTaken(part, decision, side)}
          onChange={() => actions.toggleSide(index, part, side)}
        />
        {lines.length === 0 ? messages.takeRemoval : messages.take}
      </label>
      <Chunks lines={lines}>
        {(text, line) => {
          const isPressed = taken.has(line);
          return (
            <button
              key={line}
              type="button"
              // Con Tab si passa da una parte all'altra. Fra le righe si va con le frecce.
              tabIndex={-1}
              className="compose-line"
              data-line={line}
              aria-pressed={isPressed}
              title={isPressed === true ? messages.leaveLine : messages.takeLine}
              onClick={() => actions.toggleLine(index, part, { side, line })}
            >
              <NumberedText
                text={text}
                number={section.starts[side] + line}
                tokens={tokensOf(colors, section.starts[side] + line)}
                words={section.words[side][line] ?? []}
              />
            </button>
          );
        }}
      </Chunks>
    </div>
  );
}

/** Che cosa c'era prima, e la scelta di non tenere né una parte né l'altra. */
function ClashHead(props: {
  readonly part: Clash;
  readonly index: number;
  readonly decision: Decision | undefined;
  readonly actions: ClashActions;
}) {
  const { part, index, decision, actions } = props;
  const { conflictEditor: messages } = useMessages();
  // Se una parte le ha tolte, darle ragione è già la stessa cosa.
  const canTakeNone = part.ours.length > 0 && part.theirs.length > 0;
  return (
    (part.base !== null || canTakeNone === true) && (
      <div className="compose-clash-head">
        {part.base !== null && <Before lines={part.base} />}
        {canTakeNone === true && (
          <label>
            <input
              type="checkbox"
              checked={isNoneTaken(decision)}
              onChange={() => actions.toggleNone(index)}
            />
            {messages.takeNone}
          </label>
        )}
      </div>
    )
  );
}

/** Com'erano quelle righe prima che le cambiassero tutte e due. */
function Before(props: { readonly lines: readonly string[] }) {
  const { conflictEditor: messages } = useMessages();
  return (
    <details className="compose-before">
      <summary>{messages.before}</summary>
      {props.lines.length === 0 ? (
        <p>{messages.wasNothing}</p>
      ) : (
        <CodeLines lines={props.lines} start={0} colors={NO_COLORS} />
      )}
    </details>
  );
}

/** Le frecce spostano il fuoco fra le righe di uno scontro, e da una parte all'altra. */
export function moveAmongLines(event: KeyboardEvent<HTMLElement>): void {
  const { target, key } = event;
  const isPlain = !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey;
  const side = target instanceof Element ? target.closest('.compose-version') : null;
  if (isPlain === false || side === null || target instanceof HTMLElement === false) {
    return;
  }
  // La casella di una parte viene prima delle sue righe.
  const line = Number(target.dataset.line ?? -1);
  const next = nextChoice(key, side, line);
  if (next !== null) {
    event.preventDefault();
    next.focus();
  }
}

function nextChoice(key: string, side: Element, line: number): HTMLElement | null {
  const [previous, following] = [side.previousElementSibling, side.nextElementSibling];
  switch (key) {
    case 'ArrowDown':
      return choiceAt(side, line + 1);
    case 'ArrowUp':
      return choiceAt(side, line - 1);
    case 'ArrowRight':
      return following === null ? null : (choiceAt(following, line) ?? lastChoice(following));
    case 'ArrowLeft':
      return previous === null ? null : (choiceAt(previous, line) ?? lastChoice(previous));
    default:
      return null;
  }
}

function choiceAt(side: Element, line: number): HTMLElement | null {
  return line === -1 ? side.querySelector('input') : side.querySelector(`[data-line="${line}"]`);
}

function lastChoice(side: Element): HTMLElement | null {
  return [...side.querySelectorAll<HTMLElement>('input, [data-line]')].at(-1) ?? null;
}
