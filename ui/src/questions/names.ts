/** Perché un nome non va bene per un branch o un tag. */
export type NameProblem = 'empty' | 'invalid' | 'taken';

/** Le regole di git, come in `ReferenceName` del motore: qui servono a rispondere subito. */
const INVALID = /[\s~^:?*[\\\p{Cc}]|\.\.|@\{|^-|^@$|^HEAD$|\.$/u;
const INVALID_PART = /^$|^\.|\.lock$/;

/** Gli spazi non sono ammessi: diventano trattini. */
export function toReferenceName(text: string): string {
  return text.trim().replace(/\s+/g, '-');
}

export function nameProblem(name: string): NameProblem | null {
  if (name === '') {
    return 'empty';
  }
  const isInvalid = INVALID.test(name) || name.split('/').some((part) => INVALID_PART.test(part));
  return isInvalid === true ? 'invalid' : null;
}

/** `a` e `a/b` non possono stare insieme: git userebbe lo stesso nome per un file e una cartella. */
export function isTaken(name: string, known: readonly string[]): boolean {
  return known.some(
    (other) => other === name || other.startsWith(`${name}/`) || name.startsWith(`${other}/`),
  );
}
