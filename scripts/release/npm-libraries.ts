import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { type Library, licenseTexts } from './library.ts';

const ROOT = resolve(import.meta.dirname, '../..');
/** Serve solo a compilare, ma il foglio di stile che produce contiene una sua parte. */
const ALSO_INCLUDED: ReadonlySet<string> = new Set(['node_modules/tailwindcss']);

interface Locked {
  readonly dev?: boolean;
  /** Vero per i pacchetti di Talea. */
  readonly link?: boolean;
}

/** Librerie e caratteri dell'interfaccia. */
export function readNpmLibraries(): readonly Library[] {
  const lock = JSON.parse(readFileSync(resolve(ROOT, 'package-lock.json'), 'utf8')) as {
    readonly packages: Readonly<Record<string, Locked>>;
  };
  return Object.entries(lock.packages)
    .filter(([path]) => path.includes('node_modules/'))
    .filter(([path, { dev, link }]) => ALSO_INCLUDED.has(path) || (dev !== true && link !== true))
    .map(([path]) => readLibrary(resolve(ROOT, path)));
}

function readLibrary(folder: string): Library {
  const manifest = JSON.parse(readFileSync(resolve(folder, 'package.json'), 'utf8')) as {
    readonly name: string;
    readonly version: string;
    readonly license: string;
    readonly repository?: string | { readonly url: string };
  };
  const { name, version, license, repository } = manifest;
  const texts = licenseTexts(folder);
  if (texts.length === 0) {
    throw new Error(`${name} ${version} has no license text (${license})`);
  }
  const source = typeof repository === 'string' ? repository : (repository?.url ?? '');
  return { name, version, license, source, texts };
}
