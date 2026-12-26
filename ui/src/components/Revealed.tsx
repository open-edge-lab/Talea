import { useMessages } from '../i18n/language';

/**
 * Caratteri invisibili che cambiano l'ordine in cui il testo si legge: possono far sembrare innocuo un
 * comando o del codice che non lo è.
 */
const HIDDEN = /[\u202a-\u202e\u2066-\u2069]/;
const HIDDEN_ONES = /([\u202a-\u202e\u2066-\u2069])/;

export function hasHidden(text: string): boolean {
  return HIDDEN.test(text);
}

/** Testo scelto da altri, con i caratteri invisibili in vista. */
export function Revealed(props: { readonly text: string }) {
  return props.text.split(HIDDEN_ONES).map((piece, index) =>
    hasHidden(piece) === true ? (
      // biome-ignore lint/suspicious/noArrayIndexKey: i pezzi di un testo non cambiano posto
      <HiddenCharacter key={index} character={piece} />
    ) : (
      piece
    ),
  );
}

/** Al posto di un carattere invisibile, il suo codice. */
export function HiddenCharacter(props: { readonly character: string }) {
  const { hiddenCharacter } = useMessages();
  const code = props.character.charCodeAt(0).toString(16).toUpperCase();
  return (
    <span title={hiddenCharacter} className="hidden-character">
      U+{code}
    </span>
  );
}
