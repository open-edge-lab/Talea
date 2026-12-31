/**
 * Misura peso e tempi di Talea, da confrontare con gli obiettivi delle fasi.
 *
 * Uso, dopo aver compilato le versioni definitive:
 *
 *     npm run measure -- <cartella di un repository>
 */
import { execFileSync } from 'node:child_process';
import { existsSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { measureChanges } from './changes.ts';
import { measureConflicts } from './conflicts.ts';
import { median, megabytes, report } from './report.ts';
import { measureService } from './service.ts';
import { measureLiveCommits, measureOpenings, measureWindow } from './window.ts';

const RELEASE = resolve(import.meta.dirname, '../../target/release');
const SUFFIX = process.platform === 'win32' ? '.exe' : '';

const [folder] = process.argv.slice(2);
if (folder === undefined || existsSync(folder) === false) {
  throw new Error('usage: npm run measure -- <repository folder>');
}
const repository = resolve(folder);

process.env.TALEA_EXE = resolve(RELEASE, `talea${SUFFIX}`);
process.env.TALEA_DESKTOP_EXE = resolve(RELEASE, `talea-desktop${SUFFIX}`);

report('talea executable', megabytes(statSync(process.env.TALEA_EXE).size));
report('desktop executable', megabytes(statSync(process.env.TALEA_DESKTOP_EXE).size));
await measureReference(repository);
await measureService(repository);
if (process.platform === 'win32') {
  await measureWindow(repository);
  await measureOpenings(repository);
  await measureLiveCommits(repository);
  await measureChanges();
  await measureConflicts();
}

/**
 * Tempi di git da solo nello stesso momento: dicono quanto il PC è occupato da altro, e quindi
 * quanto valgono i tempi di Talea.
 */
async function measureReference(path: string): Promise<void> {
  const git = async (...args: readonly string[]) => {
    execFileSync('git', ['--no-optional-locks', ...args], { cwd: path, stdio: 'ignore' });
  };
  report('reference: one call to git', await median(() => git('rev-parse', '--git-dir')));
  report(
    'reference: git status',
    await median(() => git('status', '--porcelain=v2', '--untracked-files=all')),
  );
}
