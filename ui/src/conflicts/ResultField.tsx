import { type KeyboardEvent, memo, useLayoutEffect, useMemo, useRef } from 'react';
import { hasHidden } from '../components/Revealed';
import { CodeText } from '../diff/CodeText';
import { type SideColors, tokensOf } from '../diff/colors';
import type { Token } from '../diff/pieces';
import { useMessages } from '../i18n/language';
import { isForInputMethod } from '../state/input-method';
import { Chunks } from './CodeLines';
import { type Caret, caretIn, placeCaret, revealCaret } from './caret';
import { editableText, type ResultLine, withoutEnding } from './lines';
import type { Section } from './sections';

/**
 * Righe del risultato, in cui si può scrivere.
 *
 * I colori li disegna ciò che sta sotto al campo di testo, con le stesse parole negli stessi punti: così cursore,
 * selezione e tastiera sono quelli del browser.
 */
export function ResultField(props: {
  readonly lines: readonly ResultLine[];
  /** Quante righe del risultato vengono prima. */
  readonly start: number;
  readonly section: Section;
  readonly colors: SideColors;
  readonly label: string;
  /** Da dove viene, se lo si è già deciso senza chiederlo. */
  readonly description: string | undefined;
  /** Che cosa vuol dire che è vuoto. */
  readonly hint: string;
  readonly caret: Caret | null;
  readonly onWrite: (text: string, at: number) => void;
  readonly onLeave: (step: 1 | -1, column: number) => boolean;
  readonly onEnter: () => void;
}) {
  const { lines, start, section, colors, label, description, hint, caret } = props;
  const { onWrite, onLeave, onEnter } = props;
  const { conflictEditor: messages } = useMessages();
  const field = useRef<HTMLTextAreaElement>(null);
  const text = useMemo(() => editableText(lines), [lines]);
  // Il campo lo trasformerebbe in un a capo, cambiando righe che nessuno ha toccato.
  const hasLoneReturn = text.includes('\r');
  useLayoutEffect(() => {
    if (caret !== null && field.current !== null) {
      placeCaret(field.current, caret);
    }
  }, [caret]);
  // Incollando molte righe, o andando a capo in fondo, il cursore finirebbe fuori da ciò che si vede.
  // biome-ignore lint/correctness/useExhaustiveDependencies: conta quando cambia il numero di righe
  useLayoutEffect(() => {
    if (field.current !== null && document.activeElement === field.current) {
      revealCaret(field.current);
    }
  }, [lines.length]);

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (isForInputMethod(event.nativeEvent) === true) {
      return;
    }
    // Una riga vuota che è rimasta sola: cancellando non cambierebbe nulla nel testo, e il campo tacerebbe.
    const isDeleting = event.key === 'Backspace' || event.key === 'Delete';
    if (isDeleting === true && text === '' && lines.length === 1) {
      onWrite('', event.timeStamp);
    } else if (leaves(event, onLeave) === true) {
      event.preventDefault();
    }
  };

  return (
    <>
      <Numbers start={start} count={lines.length} />
      <div className="compose-field">
        <div aria-hidden="true">
          <Chunks lines={lines}>
            {(line, index) => (
              <ShownLine key={index} line={line} tokens={tokensFor(line, section, colors)} />
            )}
          </Chunks>
        </div>
        <textarea
          ref={field}
          value={text}
          rows={1}
          wrap="off"
          spellCheck={false}
          autoCapitalize="off"
          autoComplete="off"
          autoCorrect="off"
          readOnly={hasLoneReturn}
          aria-label={label}
          title={description}
          placeholder={lines.length === 0 ? hint : undefined}
          onChange={({ target, timeStamp }) => onWrite(target.value, timeStamp)}
          onKeyDown={onKeyDown}
          onFocus={onEnter}
          // Il campo è grande quanto il testo: se scorresse, cursore e parole non starebbero più insieme.
          onScroll={({ currentTarget }) => currentTarget.scrollTo(0, 0)}
        />
      </div>
      {(hasLoneReturn === true || hasHidden(text) === true) && (
        <p className="compose-remark">
          {hasLoneReturn === true
            ? messages.notEditable
            : lines.some((line) => line.from === 'you' && hasHidden(line.text) === true)
              ? messages.hiddenInWritten
              : messages.hiddenInResult}
        </p>
      )}
    </>
  );
}

/** Un testo solo: con un elemento per riga i file lunghi rallenterebbero ogni tasto premuto. */
const Numbers = memo(function Numbers(props: { readonly start: number; readonly count: number }) {
  const { start, count } = props;
  return (
    <div className="compose-numbers" aria-hidden="true">
      {Array.from({ length: count }, (_, line) => start + line + 1).join('\n')}
    </div>
  );
});

const ShownLine = memo(
  function ShownLine(props: { readonly line: ResultLine; readonly tokens: readonly Token[] }) {
    const { line, tokens } = props;
    return (
      <div className="compose-shown" data-from={line.from ?? undefined}>
        <CodeText text={withoutEnding(line.text)} tokens={tokens} changes={[]} isExact />
      </div>
    );
  },
  (one, other) =>
    one.line.text === other.line.text &&
    one.line.from === other.line.from &&
    isSameTokens(one.tokens, other.tokens),
);

function isSameTokens(one: readonly Token[], other: readonly Token[]): boolean {
  return (
    one.length === other.length &&
    one.every(({ from, to, name }, index) => {
      const token = other[index];
      return token?.from === from && token.to === to && token.name === name;
    })
  );
}

/** Con le frecce si passa da un pezzo all'altro, come se il risultato fosse un testo solo. */
function leaves(
  event: KeyboardEvent<HTMLTextAreaElement>,
  onLeave: (step: 1 | -1, column: number) => boolean,
): boolean {
  const { key, currentTarget: field } = event;
  const isPlain = !event.shiftKey && !event.altKey && !event.ctrlKey && !event.metaKey;
  if (isPlain === false || field.selectionStart !== field.selectionEnd) {
    return false;
  }
  const { line, column } = caretIn(field);
  const last = field.value.split('\n').length - 1;
  return (
    (key === 'ArrowUp' && line === 0 && onLeave(-1, column)) ||
    (key === 'ArrowDown' && line === last && onLeave(1, column))
  );
}

/** Gli stessi colori che la riga ha nella versione da cui viene. */
function tokensFor(
  { source }: ResultLine,
  { starts }: Section,
  colors: SideColors,
): readonly Token[] {
  if (source === null) {
    return [];
  }
  const { side, line } = source;
  return tokensOf(side === 'ours' ? colors.before : colors.after, starts[side] + line);
}
