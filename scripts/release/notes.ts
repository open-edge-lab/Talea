/**
 * Stampa le novità di una versione, prese da CHANGELOG.md.
 *
 * Uso: node scripts/release/notes.ts v0.1.0
 *
 * Si ferma se il tag non corrisponde alla versione scritta nel progetto, o se mancano le novità.
 */
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const ROOT = resolve(import.meta.dirname, '../..');
const read = (file: string) => readFileSync(resolve(ROOT, file), 'utf8');
const inPackage = (file: string) =>
  (JSON.parse(read(file)) as { readonly version: string }).version;

const [tag] = process.argv.slice(2);
if (tag === undefined) {
  throw new Error('usage: node scripts/release/notes.ts <tag>');
}
const versions = {
  'Cargo.toml': /^version = "(.+)"$/m.exec(read('Cargo.toml'))?.[1],
  'package.json': inPackage('package.json'),
  'ui/package.json': inPackage('ui/package.json'),
};
for (const [file, version] of Object.entries(versions)) {
  if (tag !== `v${version}`) {
    throw new Error(`the tag is ${tag} but ${file} says ${version}`);
  }
}
const [, notes] = read('CHANGELOG.md').split(`\n## ${tag.slice(1)}`);
if (notes === undefined) {
  throw new Error(`CHANGELOG.md does not describe ${tag}`);
}
// Dopo la data, fino alla versione precedente.
const [body = ''] = notes.slice(notes.indexOf('\n')).split('\n## ');
// GitHub va a capo dove va a capo il testo: frasi e voci di elenco tornano su una riga sola.
process.stdout.write(`${body.trim().replace(/(?<!\n)\n(?![\n-])\s*/g, ' ')}\n`);
