import type { Person } from '../generated/api';

/** Nome con cui mostrare una persona: il suo, se l'ha scritto. */
export function nameOf(person: Person): string {
  return person.name ?? person.login;
}

/** Le prime lettere di un nome, al massimo due. */
export function initialsOf(name: string): string {
  const words = name.split(/[\s._-]+/).filter((word) => /[\p{L}\p{N}]/u.test(word));
  const first = words[0];
  const last = words.length > 1 ? words.at(-1) : undefined;
  return [first, last]
    .map((word) => [...(word ?? '')].find((letter) => /[\p{L}\p{N}]/u.test(letter)) ?? '')
    .join('')
    .toUpperCase();
}

/** Tinta delle iniziali: la stessa persona ha sempre la stessa. */
export function hueOf(name: string): number {
  return [...name].reduce((hue, letter) => (hue * 31 + (letter.codePointAt(0) ?? 0)) % 360, 7);
}
