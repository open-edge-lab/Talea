import { type ChildProcess, execFileSync } from 'node:child_process';
import { rm } from 'node:fs/promises';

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
    execFileSync('taskkill', ['/PID', String(program.pid), '/T', '/F'], { stdio: 'ignore' });
  } else {
    program.kill();
  }
  await exited;
}

/** Elimina una cartella del test, dando tempo al sistema di rilasciarne i file. */
export function removeFolder(folder: string): Promise<void> {
  return rm(folder, { recursive: true, force: true, maxRetries: 8, retryDelay: 100 });
}
