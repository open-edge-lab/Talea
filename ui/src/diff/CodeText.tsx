import { HiddenCharacter, hasHidden } from '../components/Revealed';
import { piecesOf, type Token } from './pieces';
import type { Range } from './words';

/** Una riga più lunga non si legge comunque: di solito è codice compresso. */
const LONGEST_LINE = 5000;

/** Una riga di codice con i suoi colori, ciò che è cambiato e i caratteri invisibili in vista. */
export function CodeText(props: {
  readonly text: string;
  readonly tokens: readonly Token[];
  readonly changes: readonly Range[];
  /** Vero se deve occupare lo stesso spazio del testo com'è: sta sotto a un campo in cui si scrive. */
  readonly isExact?: boolean;
}) {
  const { text, tokens, changes, isExact = false } = props;
  if (isExact === true) {
    return tokens.length === 0 || text.length > LONGEST_LINE ? text : colored(text, tokens);
  }
  // Nelle righe di Windows resta un ritorno a capo invisibile, che non va mostrato.
  const line = text.endsWith('\r') === true ? text.slice(0, -1) : text;
  if (line.length > LONGEST_LINE) {
    return `${line.slice(0, LONGEST_LINE)}…`;
  }
  if (tokens.length === 0 && changes.length === 0 && hasHidden(line) === false) {
    return line;
  }
  return piecesOf(line, tokens, changes).map(({ text: piece, name, isChanged, isHidden }, index) =>
    isHidden === true ? (
      // biome-ignore lint/suspicious/noArrayIndexKey: i pezzi di una riga non cambiano posto
      <HiddenCharacter key={index} character={piece} />
    ) : name === null && isChanged === false ? (
      piece
    ) : (
      <span
        // biome-ignore lint/suspicious/noArrayIndexKey: i pezzi di una riga non cambiano posto
        key={index}
        className={name ?? undefined}
        data-changed={isChanged === true ? true : undefined}
      >
        {piece}
      </span>
    ),
  );
}

function colored(text: string, tokens: readonly Token[]) {
  return piecesOf(text, tokens, []).map(({ text: piece, name }, index) =>
    name === null ? (
      piece
    ) : (
      // biome-ignore lint/suspicious/noArrayIndexKey: i pezzi di una riga non cambiano posto
      <span key={index} className={name}>
        {piece}
      </span>
    ),
  );
}
