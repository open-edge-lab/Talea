/** Ogni terminale la legge così com'è. */
const PLAIN = /^[\p{L}\p{N}_./:+…-][\p{L}\p{M}\p{N}_./:+…=@~-]*$/u;

/**
 * Fra virgolette doppie, almeno in un terminale vuol dire altro. PowerShell accetta anche quelle tipografiche; una
 * barra rovesciata conta solo davanti a un'altra o alla fine.
 */
const SPECIAL_IN_QUOTES = /["“”„$`!\p{Cc}]|\\(?=\\|$)/u;

/** Pezzi da scrivere in modi diversi: da codificare, fra virgolette doppie, fra virgolette semplici. */
const PIECES = /(["\p{Cc}]+)|(['‘’‚‛&|<>^%\\]+)|([^"\p{Cc}'‘’‚‛&|<>^%\\]+)/gu;

/**
 * Un argomento come lo si scriverebbe nel terminale. I nomi di file e di branch li sceglie anche chi ha preparato il
 * repository: un comando copiato dal log non deve farne partire un altro, né in bash, né in PowerShell o in cmd.
 */
export function shellWord(word: string): string {
  if (PLAIN.test(word) === true) {
    return word;
  }
  if (SPECIAL_IN_QUOTES.test(word) === false) {
    return `"${word}"`;
  }
  return word.replace(PIECES, (_, coded?: string, double?: string, single?: string) => {
    if (coded !== undefined) {
      return `$'${[...coded].map(escaped).join('')}'`;
    }
    return double === undefined ? `'${single}'` : `"${double.replaceAll('\\', '\\\\')}"`;
  });
}

function escaped(character: string): string {
  const code = character.charCodeAt(0);
  const digits = code.toString(16);
  return code < 0x80 ? `\\x${digits.padStart(2, '0')}` : `\\u${digits.padStart(4, '0')}`;
}
