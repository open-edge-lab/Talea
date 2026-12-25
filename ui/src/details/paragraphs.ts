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

function joinWrappedLines(block: string): string {
  const lines: string[] = [];
  for (const line of block.trimEnd().split('\n')) {
    const previous = lines.at(-1);
    if (previous !== undefined && isContinuation(line, previous) === true) {
      lines[lines.length - 1] = `${previous} ${line.trim()}`;
    } else {
      lines.push(line);
    }
  }
  return lines.join('\n');
}

function isContinuation(line: string, previous: string): boolean {
  if (LIST_ITEM.test(line) === true || SIGNATURE.test(line) === true) {
    return false;
  }
  // Un rientro continua una voce di elenco; altrimenti è codice, che va lasciato com'è.
  const isIndented = INDENTED.test(line) || INDENTED.test(previous);
  return LIST_ITEM.test(previous) || isIndented === false;
}
