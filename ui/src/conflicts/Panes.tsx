import { useCallback, useMemo } from 'react';
import { Icon } from '../components/Icon';
import type { SideColors } from '../diff/colors';
import { useTextColors } from '../diff/use-colors';
import type { ConflictContent } from '../generated/api';
import { useMessages } from '../i18n/language';
import { PaneContext } from './CodeLines';
import {
  countIn,
  type Draft,
  linesIn,
  toggleLine,
  toggleNone,
  toggleSide,
  versionsOf,
  write,
} from './draft';
import type { DraftActions } from './drafts';
import { ResultPart } from './ResultPart';
import { type Fold, foldOf, type Section, sectionsOf } from './sections';
import type { Places } from './use-places';
import { type ClashActions, moveAmongLines, VersionsPart } from './Versions';

/** Fino a qui le righe si disegnano tutte, così le trova anche la ricerca del browser. */
const MOST_LINES_AT_ONCE = 1500;

interface PanesProps {
  readonly path: string;
  readonly content: Extract<ConflictContent, { kind: 'text' }>;
  readonly draft: Draft;
  readonly drafting: DraftActions;
  readonly places: Places;
}

/** Ciò che serve a tutti e due i riquadri. */
interface Shown extends PanesProps {
  readonly sections: readonly Section[];
  /** Righe nascoste in ogni pezzo, se l'utente non le ha volute vedere. */
  readonly folds: readonly (Fold | null)[];
  readonly colors: SideColors;
  readonly isLazy: boolean;
}

/** Le versioni e il risultato, che scorrono ognuno per conto suo. */
export function Panes(props: PanesProps) {
  const { path, content } = props;
  const { parts } = content;
  const { conflictEditor: messages } = useMessages();
  const texts = useMemo(() => {
    const versions = parts.map(versionsOf);
    return {
      before: versions.flatMap(({ ours }) => ours),
      after: versions.flatMap(({ theirs }) => theirs),
    };
  }, [parts]);
  const shown: Shown = {
    ...props,
    sections: useMemo(() => sectionsOf(parts), [parts]),
    folds: useMemo(() => parts.map((_, index) => foldOf(parts, index)), [parts]),
    colors: useTextColors(texts, path),
    isLazy: texts.before.length + texts.after.length > MOST_LINES_AT_ONCE,
  };
  return (
    <>
      <VersionsPane {...shown} />
      <div className="compose-heads compose-result-head">
        <h2>
          <Icon name="check" />
          <strong>{messages.result}</strong>
          <span className="text-muted">{messages.resultHint}</span>
        </h2>
      </div>
      <ResultPane {...shown} />
    </>
  );
}

function VersionsPane(props: Shown) {
  const { draft, drafting, places, sections, folds, colors, isLazy } = props;
  const { versions: viewport, current, expanded, show, expand } = places;
  const actions = useMemo<ClashActions>(
    () => ({
      toggleSide: (index, part, side) => {
        drafting.change((known) => toggleSide(known, index, part, side));
        show(index);
      },
      toggleLine: (index, side, line) => {
        drafting.change((known) => toggleLine(known, index, { side, line }));
        show(index);
      },
      toggleNone: (index) => {
        drafting.change((known) => toggleNone(known, index));
        show(index);
      },
    }),
    [drafting, show],
  );
  return (
    <PaneContext value={useMemo(() => ({ viewport, isLazy }), [viewport, isLazy])}>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: le frecce spostano il fuoco fra i pulsanti che contiene */}
      <div
        ref={viewport}
        className="code compose-pane"
        data-pane="versions"
        onKeyDown={moveAmongLines}
        onFocus={({ target }) => {
          const part = target.closest<HTMLElement>('[data-part]')?.dataset.part;
          if (part !== undefined) {
            show(Number(part));
          }
        }}
      >
        {sections.map((section, index) => {
          const decision = draft.get(index);
          return (
            <VersionsPart
              // biome-ignore lint/suspicious/noArrayIndexKey: i pezzi di un file non cambiano posto
              key={index}
              section={section}
              index={index}
              // Ciò che si scrive riguarda solo il risultato: a ogni tasto qui non cambia nulla.
              decision={decision?.kind === 'written' ? undefined : decision}
              fold={expanded.has(index) === true ? null : (folds[index] ?? null)}
              isCurrent={index === current}
              colors={colors}
              actions={actions}
              onExpand={expand}
            />
          );
        })}
      </div>
    </PaneContext>
  );
}

function ResultPane(props: Shown) {
  const { content, draft, drafting, places, sections, folds, colors, isLazy } = props;
  const { parts, lineEnding } = content;
  const { result: viewport, clashes, current, expanded, caret, show, expand, leave } = places;
  const onWrite = useCallback(
    (index: number, text: string, at: number) => {
      const part = parts[index];
      if (part !== undefined) {
        drafting.change(
          (known) => write(known, index, linesIn(text, countIn(part, known.get(index)))),
          { part: index, at, lines: text.split('\n').length },
        );
      }
    },
    [parts, drafting],
  );
  let next = 0;
  return (
    <PaneContext value={useMemo(() => ({ viewport, isLazy }), [viewport, isLazy])}>
      <div ref={viewport} className="code compose-pane" data-pane="result">
        <div className="code-content">
          {sections.map((section, index) => {
            const decision = draft.get(index);
            const start = next;
            next += countIn(section.part, decision);
            const clash = clashes.indexOf(index);
            // Chi ci ha scritto deve vedere ciò che ha scritto.
            const isWhole = expanded.has(index) === true || decision !== undefined;
            return (
              <ResultPart
                // biome-ignore lint/suspicious/noArrayIndexKey: i pezzi di un file non cambiano posto
                key={index}
                section={section}
                index={index}
                decision={decision}
                lineEnding={lineEnding}
                start={start}
                fold={isWhole === true ? null : (folds[index] ?? null)}
                clash={clash === -1 ? null : clash + 1}
                isCurrent={index === current}
                colors={colors}
                caret={caret?.part === index ? caret.caret : null}
                onWrite={onWrite}
                onExpand={expand}
                onLeave={leave}
                onEnter={show}
              />
            );
          })}
        </div>
      </div>
    </PaneContext>
  );
}
