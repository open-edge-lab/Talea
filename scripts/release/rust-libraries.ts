import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { type Library, licenseTexts } from './library.ts';

const ROOT = resolve(import.meta.dirname, '../..');
/** Programmi che si distribuiscono. */
const PROGRAMS: ReadonlySet<string> = new Set(['talea-cli', 'talea-desktop']);
/** Librerie senza il testo della licenza, che è lo stesso di un'altra. */
const SAME_AS: Readonly<Record<string, string>> = {
  'alloc-stdlib': 'alloc-no-stdlib',
  selectors: 'cssparser',
};

interface Package {
  readonly id: string;
  readonly name: string;
  readonly version: string;
  readonly license: string | null;
  readonly repository: string | null;
  readonly authors: readonly string[];
  readonly manifest_path: string;
  /** Assente per i pacchetti di Talea. */
  readonly source: string | null;
}

interface Node {
  readonly id: string;
  readonly deps: readonly {
    readonly pkg: string;
    /** `kind` manca per le librerie che finiscono nel programma, e non servono solo a compilarlo. */
    readonly dep_kinds: readonly { readonly kind: string | null }[];
  }[];
}

export function readRustLibraries(): readonly Library[] {
  const output = execFileSync('cargo', ['metadata', '--format-version', '1', '--locked'], {
    cwd: ROOT,
    maxBuffer: 256 * 1024 * 1024,
  });
  const metadata = JSON.parse(output.toString()) as {
    readonly packages: readonly Package[];
    readonly resolve: { readonly nodes: readonly Node[] };
  };
  const packages = distributed(metadata.packages, metadata.resolve.nodes);
  return packages.map((library) => ({
    name: library.name,
    version: library.version,
    license: library.license ?? 'see the text below',
    source: library.repository ?? '',
    texts: textsOf(library, packages),
  }));
}

function distributed(packages: readonly Package[], nodes: readonly Node[]): readonly Package[] {
  const dependencies = new Map(nodes.map(({ id, deps }) => [id, deps]));
  const pending = packages.filter(({ name }) => PROGRAMS.has(name)).map(({ id }) => id);
  const found = new Set<string>();
  for (let id = pending.pop(); id !== undefined; id = pending.pop()) {
    if (found.has(id) === false) {
      found.add(id);
      const inside = dependencies.get(id)?.filter(({ dep_kinds }) => dep_kinds.some(isIncluded));
      pending.push(...(inside ?? []).map(({ pkg }) => pkg));
    }
  }
  return packages.filter(({ id, source }) => source !== null && found.has(id));
}

function isIncluded({ kind }: { readonly kind: string | null }): boolean {
  return kind === null;
}

function textsOf(library: Package, all: readonly Package[]): readonly string[] {
  const own = licenseTexts(dirname(library.manifest_path));
  if (own.length > 0) {
    return own;
  }
  const twin = all.find(({ name }) => name === SAME_AS[library.name]);
  if (twin !== undefined) {
    return textsOf(twin, all);
  }
  // Fra più licenze a scelta basta rispettarne una.
  const choices = (library.license ?? '').split(/ OR |\//).map((choice) => choice.trim());
  if (choices.includes('Apache-2.0') === true) {
    return [readFileSync(resolve(ROOT, 'LICENSE'), 'utf8')];
  }
  if (choices.includes('MIT') === true) {
    return [mitLicense(library)];
  }
  throw new Error(`${library.name} ${library.version} has no license text (${library.license})`);
}

function mitLicense({ name, authors }: Package): string {
  const holders = authors.length > 0 ? authors.join(', ') : `the authors of ${name}`;
  return `MIT License

Copyright (c) ${holders}

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without
limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the
Software, and to permit persons to whom the Software is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL
THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF
CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
`;
}
