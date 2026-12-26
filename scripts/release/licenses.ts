/**
 * Scrive le licenze delle librerie distribuite insieme a Talea.
 *
 * Uso: node scripts/release/licenses.ts <file da scrivere>
 *
 * L'elenco vale per tutti i sistemi: qualche libreria serve solo su uno. Se di una manca il testo della
 * licenza lo script si ferma, perché decidere che cosa farne spetta a una persona.
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import type { Library } from './library.ts';
import { readNpmLibraries } from './npm-libraries.ts';
import { readRustLibraries } from './rust-libraries.ts';

const INTRODUCTION = `Talea includes the following third-party software. Each license applies to the software listed above it.
Some of it is used on one operating system only.
`;
const SEPARATOR = '-'.repeat(100);

const [destination] = process.argv.slice(2);
if (destination === undefined) {
  throw new Error('usage: node scripts/release/licenses.ts <destination>');
}
const libraries = [...readRustLibraries(), ...readNpmLibraries()];
mkdirSync(dirname(destination), { recursive: true });
writeFileSync(destination, [INTRODUCTION, ...describe(libraries)].join(`\n${SEPARATOR}\n\n`));

/** Le librerie con lo stesso testo stanno insieme, così ogni licenza compare una volta sola. */
function describe(all: readonly Library[]): readonly string[] {
  const byText = new Map<string, { readonly text: string; readonly users: Set<string> }>();
  for (const { name, version, license, source, texts } of all) {
    for (const text of texts) {
      const key = text.replace(/\s+/g, ' ').trim();
      const group = byText.get(key) ?? { text: text.trim(), users: new Set<string>() };
      group.users.add(`${name} ${version} (${license}) ${source}`.trimEnd());
      byText.set(key, group);
    }
  }
  return [...byText.values()]
    .map(({ text, users }) => `${[...users].sort().join('\n')}\n\n${text}\n`)
    .sort();
}
