import type { ConflictPart, LineEnding } from '../generated/api';
import {
  editableText,
  endingOf,
  type ResultLine,
  type TakenLine,
  versionsOf,
  withoutEnding,
} from './lines';

export const NEWLINES: Readonly<Record<LineEnding, string>> = { lf: '\n', crlf: '\r\n' };

/**
 * Righe di un pezzo, dopo che l'utente ne ha cambiato il testo.
 *
 * Quelle che non ha toccato restano com'erano, fine riga compreso. Una nuova va a capo come quella di cui prende il
 * posto, o come la più vicina: nello stesso file possono farlo in modi diversi.
 */
export function rewrite(
  part: ConflictPart,
  before: readonly ResultLine[],
  text: string,
  usual: LineEnding,
): readonly ResultLine[] {
  const texts = linesIn(text, before);
  const start = countSame(before.length, texts.length, (index) => [before[index], texts[index]]);
  const end = countSame(before.length - start, texts.length - start, (index) => [
    before.at(-1 - index),
    texts.at(-1 - index),
  ]);
  const [above, replaced, below] = [
    before.slice(0, start),
    before.slice(start, before.length - end),
    before.slice(before.length - end),
  ];
  const known = knownLines(part);
  let near = nearestEnding(above, below, part) ?? NEWLINES[usual];
  const written = texts.slice(start, texts.length - end).map((line, index): ResultLine => {
    near = endingOf(replaced[index]?.text ?? '') || near;
    return { text: line + near, from: 'you', source: known.get(line) ?? null };
  });
  return closed([...above, ...written, ...below], isClosed(part, before), near);
}

/** Righe di un testo appena modificato. */
function linesIn(text: string, before: readonly ResultLine[]): readonly string[] {
  if (before.length === 0) {
    // Dove non c'è nulla l'ultimo a capo di ciò che si incolla chiude l'ultima riga: una vuota non l'ha chiesta nessuno.
    return text === '' ? [] : text.replace(/\n$/, '').split('\n');
  }
  // Senza testo non ne resta nessuna, a meno che si sia tolta una di due righe vuote.
  return text === '' && editableText(before) !== '\n' ? [] : text.split('\n');
}

/** Quante righe sono rimaste uguali di seguito, a partire da un capo. */
function countSame(
  before: number,
  after: number,
  pair: (index: number) => readonly [ResultLine | undefined, string | undefined],
): number {
  const most = Math.min(before, after);
  let count = 0;
  while (count < most) {
    const [line, text] = pair(count);
    if (line === undefined || withoutEnding(line.text) !== text) {
      break;
    }
    count += 1;
  }
  return count;
}

function nearestEnding(
  above: readonly ResultLine[],
  below: readonly ResultLine[],
  part: ConflictPart,
): string | undefined {
  const { ours, theirs } = versionsOf(part);
  const hasOne = (text: string) => endingOf(text) !== '';
  const line = above.findLast(({ text }) => hasOne(text)) ?? below.find(({ text }) => hasOne(text));
  const text = line?.text ?? ours.find(hasOne) ?? theirs.find(hasOne);
  return text === undefined ? undefined : endingOf(text);
}

/** Falso se lì il file finisce senza andare a capo. */
function isClosed(part: ConflictPart, before: readonly ResultLine[]): boolean {
  const { ours, theirs } = versionsOf(part);
  const last = before.at(-1)?.text ?? ours.at(-1) ?? theirs.at(-1);
  return last === undefined || endingOf(last) !== '';
}

/** Solo l'ultima riga di un file può non andare a capo. Se era così resta così, anche se adesso è un'altra. */
function closed(
  lines: readonly ResultLine[],
  isLastClosed: boolean,
  ending: string,
): readonly ResultLine[] {
  return lines.map((line, index) => {
    const isOpen = index === lines.length - 1 && isLastClosed === false;
    if (isOpen === (endingOf(line.text) === '')) {
      return line;
    }
    return { ...line, text: withoutEnding(line.text) + (isOpen === true ? '' : ending) };
  });
}

type KnownLines = ReadonlyMap<string, TakenLine>;

/** Si cercano a ogni tasto premuto, e un pezzo può avere migliaia di righe. */
const KNOWN_LINES = new WeakMap<ConflictPart, KnownLines>();

/** Dove si trova un testo nelle due versioni di un pezzo. Se è in tutte e due vale la nostra. */
function knownLines(part: ConflictPart): KnownLines {
  const versions = versionsOf(part);
  const known =
    KNOWN_LINES.get(part) ??
    new Map(
      (['theirs', 'ours'] as const).flatMap((side) =>
        versions[side].map((text, line) => [withoutEnding(text), { side, line }] as const),
      ),
    );
  KNOWN_LINES.set(part, known);
  return known;
}
