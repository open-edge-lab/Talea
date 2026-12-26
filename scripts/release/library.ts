import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

/** Libreria distribuita insieme a Talea. */
export interface Library {
  readonly name: string;
  readonly version: string;
  /** Licenza come la dichiara chi la distribuisce, per esempio `MIT OR Apache-2.0`. */
  readonly license: string;
  /** Dove si trova il codice sorgente. Vuoto se non è indicato. */
  readonly source: string;
  readonly texts: readonly string[];
}

const LICENSE_FILE = /^(licen[cs]e|copying|copyright|notice|unlicense)/i;

/** Testi delle licenze che una libreria porta con sé. */
export function licenseTexts(folder: string): readonly string[] {
  return readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && LICENSE_FILE.test(entry.name))
    .map((entry) => readFileSync(join(folder, entry.name), 'utf8'));
}
