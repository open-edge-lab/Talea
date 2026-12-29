import { type ChildProcess, execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, readdirSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { isolatedGit, removeFolder, stopWithChildren } from './temporary.ts';

const EXECUTABLE = process.platform === 'win32' ? 'talea.exe' : 'talea';

/** Eseguibile da provare: quello indicato in TALEA_EXE o l'ultimo compilato in sviluppo. */
export function taleaExecutable(): string {
  return process.env.TALEA_EXE ?? resolve(import.meta.dirname, '../../target/debug', EXECUTABLE);
}

/** Servizio vero su una porta libera, con una cartella dei dati temporanea. */
export class TestService {
  readonly url: string;
  readonly port: string;
  private readonly process: ChildProcess;
  private readonly home: string;

  private constructor(process: ChildProcess, home: string, url: string) {
    this.process = process;
    this.home = home;
    this.url = url;
    this.port = new URL(url).port;
  }

  static async start(
    roots: readonly string[],
    environment: Readonly<Record<string, string>> = {},
  ): Promise<TestService> {
    const home = mkdtempSync(join(tmpdir(), 'talea-home-'));
    const args = [
      'serve',
      '--no-open',
      '--port',
      '0',
      ...roots.flatMap((root) => ['--root', root]),
    ];
    const service = spawn(taleaExecutable(), args, {
      env: { ...process.env, ...isolatedGit(home), ...environment, TALEA_HOME: home },
      stdio: ['ignore', 'pipe', 'inherit'],
      windowsHide: true,
    });
    for await (const line of createInterface({ input: service.stdout })) {
      const url = /https:\/\/localhost:\d+/.exec(line);
      if (url !== null) {
        return new TestService(service, home, url[0]);
      }
    }
    throw new Error(`the service stopped before listening (exit code ${service.exitCode})`);
  }

  /** Identificatore del processo, per misurarne la memoria. */
  get pid(): number {
    const { pid } = this.process;
    if (pid === undefined) {
      throw new Error('the process did not start');
    }
    return pid;
  }

  /** Nuovo link di accesso, ottenuto con il comando che userebbe l'utente. */
  signInLink(): string {
    return execFileSync(taleaExecutable(), ['open', '--print', '--port', this.port], {
      env: { ...process.env, TALEA_HOME: this.home },
      encoding: 'utf8',
      windowsHide: true,
    }).trim();
  }

  /** Contenuto di tutti i log scritti finora. */
  logs(): string {
    const folder = join(this.home, 'talea', 'logs');
    return readdirSync(folder)
      .map((file) => readFileSync(join(folder, file), 'utf8'))
      .join('\n');
  }

  async stop(): Promise<void> {
    await stopWithChildren(this.process);
    await removeFolder(this.home);
  }
}
