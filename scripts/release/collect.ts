/**
 * Raccoglie i pacchetti appena compilati, con nomi che dicono per quale sistema sono.
 *
 * Uso: node scripts/release/collect.ts <sistema> <cartella dei programmi compilati> <destinazione>
 */
import { execFileSync } from 'node:child_process';
import { cpSync, globSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';

const ROOT = resolve(import.meta.dirname, '../..');
/** Programmi di installazione della finestra: dove li lascia Tauri e come si chiamano alla fine. */
const INSTALLERS = [
  { files: 'bundle/nsis/*.exe', ending: '-setup.exe' },
  { files: 'bundle/dmg/*.dmg', ending: '.dmg' },
  { files: 'bundle/deb/*.deb', ending: '.deb' },
  { files: 'bundle/appimage/*.AppImage', ending: '.AppImage' },
];
/** Ciò che accompagna il comando `talea`. */
const DOCUMENTS = ['LICENSE', 'README.md', 'target/licenses/THIRD-PARTY-LICENSES.txt'];

const [system, compiled, destination] = process.argv.slice(2);
if (system === undefined || compiled === undefined || destination === undefined) {
  throw new Error(
    'usage: node scripts/release/collect.ts <system> <compiled folder> <destination>',
  );
}
const manifest = readFileSync(join(ROOT, 'package.json'), 'utf8');
const { version } = JSON.parse(manifest) as { readonly version: string };
mkdirSync(destination, { recursive: true });
copyInstallers(compiled, destination, `Talea-${version}-${system}`);
archiveCommand(compiled, destination, `talea-cli-${version}-${system}`);

function copyInstallers(from: string, to: string, name: string): void {
  const found = INSTALLERS.flatMap(({ files, ending }) =>
    globSync(files, { cwd: from }).map((file) => ({ file, ending })),
  );
  if (found.length === 0) {
    throw new Error(`no installer in ${from}`);
  }
  for (const { file, ending } of found) {
    cpSync(join(from, file), join(to, `${name}${ending}`));
  }
}

/** Il comando `talea` non ha un programma di installazione: è una cartella compressa. */
function archiveCommand(from: string, to: string, name: string): void {
  const isWindows = process.platform === 'win32';
  const folder = join(to, name);
  mkdirSync(folder);
  const program = join(from, isWindows === true ? 'talea.exe' : 'talea');
  for (const file of [program, ...DOCUMENTS.map((document) => join(ROOT, document))]) {
    cpSync(file, join(folder, basename(file)));
  }
  // Quello di Windows sa scrivere gli zip; quello di Git, che può venire prima nel PATH, no.
  const tar =
    isWindows === true ? join(process.env.SystemRoot ?? '', 'System32', 'tar.exe') : 'tar';
  const options = isWindows === true ? ['-a', '-cf', `${name}.zip`] : ['-czf', `${name}.tar.gz`];
  execFileSync(tar, [...options, name], { cwd: to, stdio: 'inherit' });
  rmSync(folder, { recursive: true });
}
