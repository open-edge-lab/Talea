import type { ConflictPart, ConflictSide, LineEnding } from '../generated/api';
import { withMarkFirst } from './byte-order-mark';
import { type ResultLine, type TakenLine, versionsOf, withoutEnding } from './lines';
import { NEWLINES, rewrite } from './writing';

/** Righe che restano di un pezzo di file, nel loro ordine. Nessuna, se lì si tolgono. */
export type Decision = readonly ResultLine[];

/** Decisioni prese su un file, per pezzo. Senza, uno scontro è aperto e il resto è già a posto. */
export type Draft = ReadonlyMap<number, Decision>;

export const EMPTY_DRAFT: Draft = new Map();

export type Clash = Extract<ConflictPart, { kind: 'clash' }>;

/** Posizioni dei pezzi in cui le due versioni si scontrano. */
export function clashesOf(parts: readonly ConflictPart[]): readonly number[] {
  return parts.flatMap(({ kind }, index) => (kind === 'clash' ? [index] : []));
}

/** Righe di una parte che si sono prese. */
export function takenFrom(decision: Decision | undefined, side: ConflictSide): ReadonlySet<number> {
  return new Set(
    decision?.flatMap(({ from, source }) =>
      from === side && source !== null ? [source.line] : [],
    ),
  );
}

/** Vero se due decisioni tengono le stesse righe delle due parti, qualunque cosa si sia scritto. */
export function hasSameLines(one: Decision | undefined, other: Decision | undefined): boolean {
  if (one === other || one === undefined || other === undefined) {
    return one === other;
  }
  return isNoneTaken(one) === isNoneTaken(other) && takenLines(one) === takenLines(other);
}

function takenLines(decision: Decision): string {
  return (['ours', 'theirs'] as const).map((side) => [...takenFrom(decision, side)]).join(' ');
}

/** Vero se di uno scontro si è presa tutta una parte. Se è vuota, vuol dire togliere quelle righe. */
export function isWholeTaken(
  part: Clash,
  decision: Decision | undefined,
  side: ConflictSide,
): boolean {
  return part[side].length === 0
    ? isNoneTaken(decision)
    : takenFrom(decision, side).size === part[side].length;
}

/** Prende o lascia una parte intera di uno scontro. Prendendole entrambe conta l'ordine. */
export function toggleSide(draft: Draft, index: number, part: Clash, side: ConflictSide): Draft {
  const decision = draft.get(index);
  const isTaken = isWholeTaken(part, decision, side);
  if (part[side].length === 0) {
    return decide(draft, index, isTaken === true ? null : []);
  }
  const lines = decision ?? [];
  if (isTaken === true) {
    return keep(
      draft,
      index,
      lines.filter(({ from }) => from !== side),
    );
  }
  const taken = takenFrom(decision, side);
  const missing = linesFrom(part, side).filter(({ source }) => taken.has(source.line) === false);
  return keep(draft, index, insert(lines, missing));
}

/** Prende o lascia una riga sola. Ciò che si è scritto a mano resta. */
export function toggleLine(draft: Draft, index: number, part: Clash, taken: TakenLine): Draft {
  const { side, line } = taken;
  const lines = draft.get(index) ?? [];
  const others = lines.filter(({ from, source }) => from !== side || source?.line !== line);
  return keep(
    draft,
    index,
    others.length < lines.length
      ? others
      : insert(lines, linesFrom(part, side).slice(line, line + 1)),
  );
}

export function isNoneTaken(decision: Decision | undefined): boolean {
  return decision?.length === 0;
}

/** Non tiene né le righe di una parte né quelle dell'altra, o ci ripensa. */
export function toggleNone(draft: Draft, index: number): Draft {
  return decide(draft, index, isNoneTaken(draft.get(index)) === true ? null : []);
}

/** Prende la stessa parte in ogni scontro, e solo quella. Ciò che si è scritto altrove resta. */
export function takeEverywhere(parts: readonly ConflictPart[], draft: Draft, side: ConflictSide) {
  return parts.reduce<Draft>((all, part, index) => {
    if (part.kind !== 'clash') {
      return all;
    }
    const known = all.get(index);
    const isOnlyThat =
      isWholeTaken(part, known, side) === true && known?.length === part[side].length;
    return isOnlyThat === true ? all : decide(all, index, linesFrom(part, side));
  }, draft);
}

/** Cambia il testo di un pezzo. */
export function write(
  draft: Draft,
  index: number,
  part: ConflictPart,
  text: string,
  ending: LineEnding,
): Draft {
  return decide(draft, index, rewrite(part, resultOf(part, draft.get(index)), text, ending));
}

/** Scontri su cui non si è ancora deciso nulla. */
export function undecidedIn(parts: readonly ConflictPart[], draft: Draft): readonly number[] {
  return clashesOf(parts).filter((index) => draft.has(index) === false);
}

/** Ciò che resta di un pezzo di file. */
export function resultOf(part: ConflictPart, decision: Decision | undefined): Decision {
  if (decision !== undefined) {
    return decision;
  }
  if (part.kind === 'clash') {
    return [];
  }
  const side = part.kind === 'joined' ? part.from : 'ours';
  const from = part.kind === 'joined' ? part.from : null;
  return part.lines.map((text, line) => ({ text, from, source: { side, line } }));
}

/** Quante righe restano di un pezzo, senza calcolarle. */
export function countIn(part: ConflictPart, decision: Decision | undefined): number {
  return decision?.length ?? (part.kind === 'clash' ? 0 : part.lines.length);
}

/** Tutto ciò che si è scritto a mano. */
export function writtenIn(draft: Draft): string {
  return [...draft.values()]
    .flat()
    .flatMap(({ from, text }) => (from === 'you' ? [withoutEnding(text)] : []))
    .join('\n');
}

/** Pezzo su cui due bozze non dicono la stessa cosa. */
export function differenceBetween(one: Draft, other: Draft): number | null {
  const indexes = [...new Set([...one.keys(), ...other.keys()])];
  return indexes.find((index) => one.get(index) !== other.get(index)) ?? null;
}

/** Il file intero, con i suoi fine riga. */
export function compose(parts: readonly ConflictPart[], draft: Draft, ending: LineEnding): string {
  const lines = parts.flatMap((part, index) => {
    const result = resultOf(part, draft.get(index));
    return index === 0 ? withMarkFirst(result) : result;
  });
  return lines
    .map(({ text }, index) =>
      // Chi prende l'ultima riga di una versione, che può non andare a capo, e poi altre.
      index < lines.length - 1 && /[\r\n]$/.test(text) === false ? text + NEWLINES[ending] : text,
    )
    .join('');
}

/** Riga presa da una parte. */
type LineOfSide = ResultLine & { readonly source: TakenLine };

function linesFrom(part: Clash, side: ConflictSide): readonly LineOfSide[] {
  return versionsOf(part)[side].map((text, line) => ({
    text,
    from: side,
    source: { side, line },
  }));
}

/**
 * Aggiunge delle righe di una parte fra quelle già scelte, nell'ordine che hanno nel file. Se di quella parte non ce
 * n'erano vanno in fondo: di due parti viene prima quella scelta per prima.
 */
function insert(lines: Decision, added: readonly LineOfSide[]): Decision {
  const side = added[0]?.from;
  const numberOf = ({ from, source }: ResultLine) =>
    from === side && source !== null ? source.line : null;
  const last = lines.findLastIndex((line) => numberOf(line) !== null);
  const end = last === -1 ? lines.length : last + 1;
  const waiting = [...added];
  const merged = lines.slice(0, end).flatMap((line) => {
    const number = numberOf(line);
    const next = number === null ? 0 : waiting.findIndex(({ source }) => source.line > number);
    return [...waiting.splice(0, next === -1 ? waiting.length : next), line];
  });
  return [...merged, ...waiting, ...lines.slice(end)];
}

/** Come {@link decide}, ma lasciando l'ultima riga lo scontro torna aperto. */
function keep(draft: Draft, index: number, lines: Decision): Draft {
  return decide(draft, index, lines.length === 0 ? null : lines);
}

function decide(draft: Draft, index: number, decision: Decision | null): Draft {
  const next = new Map(draft);
  if (decision === null) {
    next.delete(index);
  } else {
    next.set(index, decision);
  }
  return next;
}
