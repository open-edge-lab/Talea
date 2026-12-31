import type { TextEncoding } from '../generated/api';

/** Ciò che Windows-1252 ha in più dei caratteri con un numero fino a 255, e i cinque posti che non usa. */
const SPECIAL = '€‚ƒ„…†‡ˆ‰Š‹ŒŽ‘’“”•–—˜™š›œžŸ\u0081\u008d\u008f\u0090\u009d';

/** Caratteri di un testo che nella codifica del file non esistono, ognuno una volta sola. */
export function unwritableIn(text: string, encoding: TextEncoding): readonly string[] {
  if (encoding === 'utf-8') {
    return [];
  }
  const isWritable = (character: string) => {
    const code = character.codePointAt(0) ?? 0;
    return code < 0x80 || (code >= 0xa0 && code <= 0xff) || SPECIAL.includes(character) === true;
  };
  return [...new Set(text)].filter((character) => isWritable(character) === false);
}
