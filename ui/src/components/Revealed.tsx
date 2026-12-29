import { useMessages } from '../i18n/language';

/**
 * Caratteri invisibili che cambiano l'ordine in cui il testo si legge: possono far sembrare innocuo un
 * comando o del codice che non lo è.
 */
const HIDDEN = /[\u202a-\u202e\u2066-\u2069]/;
/**
 * In un testo qualsiasi alcuni sono normali, per esempio dentro un'emoji. In un comando no: due che sembrano
 * uguali potrebbero non esserlo. Restano fuori solo l'a capo e il tab.
 */
const HIDDEN_IN_COMMANDS =
  /((?![\n\t])[\p{Cc}\p{Cf}\p{Zl}\p{Zp}\u00a0\u115f\u1160\u2000-\u200a\u202f\u205f\u3000\u3164\uffa0])/u;

export function hasHidden(text: string): boolean {
  return HIDDEN.test(text);
}

/** Comando scelto da altri, con i caratteri invisibili in vista. */
export function Revealed(props: { readonly text: string }) {
  return props.text.split(HIDDEN_IN_COMMANDS).map((piece, index) =>
    HIDDEN_IN_COMMANDS.test(piece) === true ? (
      // biome-ignore lint/suspicious/noArrayIndexKey: i pezzi di un testo non cambiano posto
      <HiddenCharacter key={index} character={piece} />
    ) : (
      piece
    ),
  );
}

/** Come {@link Revealed}, dove può esserci solo un testo: per esempio nel titolo di una domanda. */
export function revealed(text: string): string {
  const pieces = text.split(HIDDEN_IN_COMMANDS);
  return pieces
    .map((piece) => (HIDDEN_IN_COMMANDS.test(piece) === true ? `[${codeOf(piece)}]` : piece))
    .join('');
}

/** Al posto di un carattere invisibile, il suo codice. */
export function HiddenCharacter(props: { readonly character: string }) {
  const { hiddenCharacter } = useMessages();
  return (
    <span title={hiddenCharacter} className="hidden-character">
      {codeOf(props.character)}
    </span>
  );
}

/** Per esempio `U+202E`. */
function codeOf(character: string): string {
  const code = character.codePointAt(0)?.toString(16).toUpperCase().padStart(4, '0');
  return `U+${code}`;
}
