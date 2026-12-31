import { type ChildProcess, spawnSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { rm } from 'node:fs/promises';
import { join } from 'node:path';

/**
 * Ferma un programma avviato dal test insieme ai processi figli.
 *
 * Fermando solo la finestra, quelli della WebView resterebbero vivi ancora per un po' tenendo
 * bloccati i loro file.
 */
export async function stopWithChildren(program: ChildProcess): Promise<void> {
  if (program.exitCode !== null || program.signalCode !== null || program.pid === undefined) {
    return;
  }
  const exited = new Promise((done) => program.once('exit', done));
  if (process.platform === 'win32') {
    // Se un processo figlio finisce da sé proprio adesso risponde con un errore: gli altri li ha fermati.
    spawnSync('taskkill', ['/PID', String(program.pid), '/T', '/F'], { stdio: 'ignore' });
  }
  // Se è già fermo non fa nulla.
  program.kill();
  await exited;
}

/** Elimina una cartella del test, dando tempo al sistema di rilasciarne i file. */
export function removeFolder(folder: string): Promise<void> {
  return rm(folder, { recursive: true, force: true, maxRetries: 8, retryDelay: 100 });
}

/**
 * Configurazione di git per il programma sotto prova, al posto di quella di chi esegue le prove: gli
 * darebbe un'identità diversa, e una prova potrebbe perfino modificarla.
 */
export function isolatedGit(folder: string): Readonly<Record<string, string>> {
  const file = join(folder, 'test.gitconfig');
  const settings = [
    '[user]\n\tname = Test User\n\temail = test@example.com',
    '[core]\n\tautocrlf = false',
    '[commit]\n\tgpgsign = false',
  ];
  writeFileSync(file, `${settings.join('\n')}\n`);
  return { GIT_CONFIG_NOSYSTEM: '1', GIT_CONFIG_GLOBAL: file };
}
