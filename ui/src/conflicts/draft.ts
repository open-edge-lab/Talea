import type { ConflictPart, ConflictSide, LineEnding } from '../generated/api';

/** Riga di una delle due versioni, contando da zero nel suo pezzo di file. */
export interface TakenLine {
  readonly side: ConflictSide;
  readonly line: number;
}

/** Che cosa si è deciso per un pezzo di file. */
export type Decision =
  /** Righe prese da uno scontro, nell'ordine in cui si sono scelte le parti. */
  | { readonly kind: 'taken'; readonly lines: readonly TakenLine[] }
  /** Non ne resta nessuna: ha ragione chi le ha tolte, o l'utente non vuole né le une né le altre. */
  | { readonly kind: 'removed'; readonly by: ConflictSide | 'you' }
  /** Righe scritte a mano, senza il loro fine riga. */
  | { readonly kind: 'written'; readonly lines: readonly string[] };

/** Decisioni prese su un file, per pezzo. Senza, uno scontro è aperto e il resto è già a posto. */
export type Draft = ReadonlyMap<number, Decision>;

export const EMPTY_DRAFT: Draft = new Map();

/** Riga del risultato. */
export interface ResultLine {
  /** Con il suo fine riga. */
  readonly text: string;
  /** Di chi è, se le due versioni non sono d'accordo. */
  readonly from: ConflictSide | 'you' | null;
  /** Dove si trova la stessa riga, per darle gli stessi colori. */
  readonly source: TakenLine | null;
}

export type Clash = Extract<ConflictPart, { kind: 'clash' }>;

/** Righe di un pezzo, come le vede ognuna delle due parti. */
export function versionsOf(part: ConflictPart): Readonly<Record<ConflictSide, readonly string[]>> {
  switch (part.kind) {
    case 'same':
      return { ours: part.lines, theirs: part.lines };
    case 'joined':
      return part.from === 'ours'
        ? { ours: part.lines, theirs: part.other }
        : { ours: part.other, theirs: part.lines };
    case 'clash':
      return { ours: part.ours, theirs: part.theirs };
  }
}

/** Posizioni dei pezzi in cui le due versioni si scontrano. */
export function clashesOf(parts: readonly ConflictPart[]): readonly number[] {
  return parts.flatMap(({ kind }, index) => (kind === 'clash' ? [index] : []));
}

/** Righe di una parte che si sono prese. */
export function takenFrom(decision: Decision | undefined, side: ConflictSide): ReadonlySet<number> {
  return new Set(takenIn(decision).flatMap((taken) => (taken.side === side ? [taken.line] : [])));
}

/** Vero se di uno scontro si è presa tutta una parte. Se è vuota, vuol dire togliere quelle righe. */
export function isWholeTaken(
  part: Clash,
  decision: Decision | undefined,
  side: ConflictSide,
): boolean {
  return part[side].length === 0
    ? decision?.kind === 'removed' && decision.by === side
    : takenFrom(decision, side).size === part[side].length;
}

/** Prende o lascia una parte intera di uno scontro. Prendendole entrambe conta l'ordine. */
export function toggleSide(draft: Draft, index: number, part: Clash, side: ConflictSide): Draft {
  const decision = draft.get(index);
  if (part[side].length === 0) {
    const isChosen = isWholeTaken(part, decision, side);
    return decide(draft, index, isChosen === true ? null : { kind: 'removed', by: side });
  }
  const others = takenIn(decision).filter((taken) => taken.side !== side);
  const all = part[side].map((_, line) => ({ side, line }));
  return take(
    draft,
    index,
    isWholeTaken(part, decision, side) === true ? others : [...others, ...all],
  );
}

export function isNoneTaken(decision: Decision | undefined): boolean {
  return decision?.kind === 'removed' && decision.by === 'you';
}

/** Non tiene né le righe di una parte né quelle dell'altra, o ci ripensa. */
export function toggleNone(draft: Draft, index: number): Draft {
  const isNone = isNoneTaken(draft.get(index));
  return decide(draft, index, isNone === true ? null : { kind: 'removed', by: 'you' });
}

export function toggleLine(draft: Draft, index: number, line: TakenLine): Draft {
  const decision = draft.get(index);
  const isLine = (taken: TakenLine) => taken.side === line.side && taken.line === line.line;
  const lines = takenIn(decision);
  return take(
    draft,
    index,
    lines.some(isLine) === true
      ? lines.filter((taken) => isLine(taken) === false)
      : [...lines, line],
  );
}

/** Prende la stessa parte in ogni scontro. Ciò che si è scritto altrove resta. */
export function takeEverywhere(parts: readonly ConflictPart[], draft: Draft, side: ConflictSide) {
  return parts.reduce<Draft>((all, part, index) => {
    if (part.kind !== 'clash' || isWholeTaken(part, all.get(index), side) === true) {
      return all;
    }
    return toggleSide(decide(all, index, null), index, part, side);
  }, draft);
}

export function write(draft: Draft, index: number, lines: readonly string[]): Draft {
  return decide(draft, index, { kind: 'written', lines });
}

/**
 * Righe di un testo appena modificato, che prima ne aveva `before`.
 *
 * Senza testo non ne resta nessuna. In un pezzo vuoto un a capo ne vuol dire una vuota: due non le ha chieste nessuno.
 */
export function linesIn(text: string, before: number): readonly string[] {
  if (text === '') {
    return [];
  }
  return before === 0 && text === '\n' ? [''] : text.split('\n');
}

/** Scontri su cui non si è ancora deciso nulla. */
export function undecidedIn(parts: readonly ConflictPart[], draft: Draft): readonly number[] {
  return clashesOf(parts).filter((index) => draft.has(index) === false);
}

/** Ciò che resta di un pezzo di file. */
export function resultOf(
  part: ConflictPart,
  decision: Decision | undefined,
  ending: LineEnding,
): readonly ResultLine[] {
  switch (decision?.kind) {
    case 'removed':
      return [];
    case 'written':
      return writtenLines(part, decision.lines, ending);
    case 'taken':
      return inOrder(decision.lines).map((source) => ({
        text: versionsOf(part)[source.side][source.line] ?? '',
        from: source.side,
        source,
      }));
    case undefined:
      return settledLines(part);
  }
}

/** Ciò che è già a posto senza decidere nulla. */
function settledLines(part: ConflictPart): readonly ResultLine[] {
  if (part.kind === 'clash') {
    return [];
  }
  const side = part.kind === 'joined' ? part.from : 'ours';
  const from = part.kind === 'joined' ? part.from : null;
  return part.lines.map((text, line) => ({ text, from, source: { side, line } }));
}

type KnownLines = ReadonlyMap<string, { readonly text: string; readonly source: TakenLine }>;

/** Si cercano a ogni tasto premuto, e un pezzo può avere migliaia di righe. */
const KNOWN_LINES = new WeakMap<ConflictPart, KnownLines>();

/** Righe delle due versioni di un pezzo, senza il loro fine riga. Se sono uguali vale la nostra. */
function knownLines(part: ConflictPart): KnownLines {
  const versions = versionsOf(part);
  const known =
    KNOWN_LINES.get(part) ??
    new Map(
      (['theirs', 'ours'] as const).flatMap((side) =>
        versions[side].map(
          (text, line) => [withoutEnding(text), { text, source: { side, line } }] as const,
        ),
      ),
    );
  KNOWN_LINES.set(part, known);
  return known;
}

/** Una riga che c'era già resta com'è, fine riga e colori compresi. */
function writtenLines(
  part: ConflictPart,
  lines: readonly string[],
  ending: LineEnding,
): readonly ResultLine[] {
  const known = knownLines(part);
  return lines.map((line) => {
    const same = known.get(line);
    return {
      text: same !== undefined && same.text !== line ? same.text : line + NEWLINES[ending],
      from: 'you',
      source: same?.source ?? null,
    };
  });
}

/** Quante righe restano di un pezzo, senza calcolarle. */
export function countIn(part: ConflictPart, decision: Decision | undefined): number {
  switch (decision?.kind) {
    case 'removed':
      return 0;
    case 'written':
    case 'taken':
      return decision.lines.length;
    case undefined:
      return part.kind === 'clash' ? 0 : part.lines.length;
  }
}

/** Tutto ciò che si è scritto a mano. */
export function writtenIn(draft: Draft): string {
  return [...draft.values()]
    .flatMap((decision) => (decision.kind === 'written' ? decision.lines : []))
    .join('\n');
}

/** Pezzo su cui due bozze non dicono la stessa cosa. */
export function differenceBetween(one: Draft, other: Draft): number | null {
  const indexes = [...new Set([...one.keys(), ...other.keys()])];
  return indexes.find((index) => one.get(index) !== other.get(index)) ?? null;
}

/** Testo di un pezzo del risultato, come si modifica. */
export function editableText(lines: readonly ResultLine[]): string {
  return lines.map(({ text }) => withoutEnding(text)).join('\n');
}

/** Il file intero, con i suoi fine riga. */
export function compose(parts: readonly ConflictPart[], draft: Draft, ending: LineEnding): string {
  const lines = parts.flatMap((part, index) => resultOf(part, draft.get(index), ending));
  return lines
    .map(({ text, from }, index) => {
      if (index < lines.length - 1) {
        // Chi prende l'ultima riga di una versione, che può non andare a capo, e poi altre.
        return text.endsWith('\n') === true ? text : text + NEWLINES[ending];
      }
      // Se il file non finiva con un a capo, chi ne scrive la fine non lo aggiunge senza accorgersene.
      return from === 'you' && endsWithNewline(parts) === false ? withoutEnding(text) : text;
    })
    .join('');
}

const NEWLINES: Readonly<Record<LineEnding, string>> = { lf: '\n', crlf: '\r\n' };

export function withoutEnding(line: string): string {
  return line.replace(/\r?\n$/, '');
}

function endsWithNewline(parts: readonly ConflictPart[]): boolean {
  const last = parts.findLast((part) => versionsOf(part).ours.length > 0);
  return last === undefined || versionsOf(last).ours.at(-1)?.endsWith('\n') === true;
}

function takenIn(decision: Decision | undefined): readonly TakenLine[] {
  return decision?.kind === 'taken' ? decision.lines : [];
}

/** Prima tutte le righe della parte scelta per prima. Dentro ognuna, nell'ordine del file. */
function inOrder(lines: readonly TakenLine[]): readonly TakenLine[] {
  const [first] = lines;
  const rank = ({ side }: TakenLine) => (side === first?.side ? 0 : 1);
  return [...lines].sort((one, other) => rank(one) - rank(other) || one.line - other.line);
}

function take(draft: Draft, index: number, lines: readonly TakenLine[]): Draft {
  return decide(draft, index, lines.length === 0 ? null : { kind: 'taken', lines });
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
