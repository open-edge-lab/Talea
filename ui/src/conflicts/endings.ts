import type { ConflictPart, LineEnding } from '../generated/api';
import { MARK } from './byte-order-mark';
import { type Draft, resultOf } from './draft';
import { endingOf, type ResultLine, versionsOf, withoutEnding } from './lines';
import { NEWLINES } from './writing';

/** Ciò che una versione ha di diverso dall'altra, e che a schermo non si vede. */
export type HiddenTrait = LineEnding | 'mixed' | 'no_final_newline' | 'byte_order_mark';

/** Senza, due versioni che a schermo sono uguali sembrerebbero in conflitto per errore. */
export function hiddenTraits(
  lines: readonly string[],
  other: readonly string[],
): readonly HiddenTrait[] {
  if (lines.length === 0 || other.length === 0) {
    return [];
  }
  const [mine, theirs] = [endingsIn(lines), endingsIn(other)];
  const isOpen = (version: readonly string[]) => endingOf(version.at(-1) ?? '') === '';
  const isMarked = ([first]: readonly string[]) => first?.startsWith(MARK) === true;
  return [
    ...(mine !== null && theirs !== null && mine !== theirs ? [mine] : []),
    ...(isOpen(lines) && !isOpen(other) ? (['no_final_newline'] as const) : []),
    ...(isMarked(lines) && !isMarked(other) ? (['byte_order_mark'] as const) : []),
  ];
}

/** `null` se nessuna riga va a capo. */
function endingsIn(lines: readonly string[]): LineEnding | 'mixed' | null {
  const hasWindows = lines.some((line) => line.endsWith('\r\n'));
  const hasOthers = lines.some((line) => line.endsWith('\n') && !line.endsWith('\r\n'));
  if (hasWindows === true && hasOthers === true) {
    return 'mixed';
  }
  return hasWindows === true ? 'crlf' : hasOthers === true ? 'lf' : null;
}

/** Vero se le due versioni vanno a capo ognuna in un modo solo: allora anche il risultato dovrebbe. */
export function haveOneEnding(parts: readonly ConflictPart[]): boolean {
  const versions = parts.map(versionsOf);
  return (['ours', 'theirs'] as const).every(
    (side) => endingsIn(versions.flatMap((version) => version[side])) !== 'mixed',
  );
}

export function isMixed(parts: readonly ConflictPart[], draft: Draft): boolean {
  const lines = parts.flatMap((part, index) => resultOf(part, draft.get(index)));
  return endingsIn(lines.map(({ text }) => text)) === 'mixed';
}

/** Il risultato, con tutte le righe che vanno a capo nello stesso modo. */
export function withOneEnding(
  parts: readonly ConflictPart[],
  draft: Draft,
  ending: LineEnding,
): Draft {
  const wanted = NEWLINES[ending];
  const isOther = ({ text }: ResultLine) => endingOf(text) !== '' && endingOf(text) !== wanted;
  return parts.reduce<Draft>((all, part, index) => {
    const lines = resultOf(part, all.get(index));
    return lines.some(isOther) === false
      ? all
      : new Map(all).set(
          index,
          lines.map((line) =>
            isOther(line) === true ? { ...line, text: withoutEnding(line.text) + wanted } : line,
          ),
        );
  }, draft);
}
