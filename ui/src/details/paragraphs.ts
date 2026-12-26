const LIST_ITEM = /^\s*([-*•]|\d+[.)])\s/;
/** Per esempio `Co-authored-by: …`, una per riga in fondo al messaggio. */
const SIGNATURE = /^[A-Za-z][\w-]*: /;
const INDENTED = /^\s/;

/**
 * Divide in paragrafi il testo di un commit.
 *
 * Di solito va a capo ogni 72 caratteri: in un pannello stretto le righe si spezzerebbero due volte.
 * Frasi e voci di elenco tornano intere; righe di codice e firme finali restano come sono scritte.
 */
export function paragraphs(body: string): readonly string[] {
  return body
    .split(/\n{2,}/)
    .filter((block) => block.trim() !== '')
    .map(joinWrappedLines);
}

/** Riga come va mostrata: la prima com'è scritta e quelle che la continuano. */
interface JoinedLine {
  readonly first: string;
  readonly pieces: string[];
}

function joinWrappedLines(block: string): string {
  const joined: JoinedLine[] = [];
  for (const line of block.trimEnd().split('\n')) {
    const previous = joined.at(-1);
    if (previous !== undefined && isContinuation(line, previous.first) === true) {
      previous.pieces.push(line.trim());
    } else {
      joined.push({ first: line, pieces: [line] });
    }
  }
  return joined.map(({ pieces }) => pieces.join(' ')).join('\n');
}

/** `first` è l'inizio della riga che `line` potrebbe continuare. */
function isContinuation(line: string, first: string): boolean {
  if (LIST_ITEM.test(line) === true || SIGNATURE.test(line) === true) {
    return false;
  }
  // Un rientro continua una voce di elenco; altrimenti è codice, che va lasciato com'è.
  const isIndented = INDENTED.test(line) || INDENTED.test(first);
  return LIST_ITEM.test(first) || isIndented === false;
}
