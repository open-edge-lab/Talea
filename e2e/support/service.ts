import { type ChildProcess, execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';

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

  static async start(...roots: readonly string[]): Promise<TestService> {
    const home = mkdtempSync(join(tmpdir(), 'talea-home-'));
    const args = [
      'serve',
      '--no-open',
      '--port',
      '0',
      ...roots.flatMap((root) => ['--root', root]),
    ];
    const service = spawn(taleaExecutable(), args, {
      env: { ...process.env, TALEA_HOME: home },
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
    if (this.process.exitCode === null) {
      const exited = new Promise((done) => this.process.once('exit', done));
      this.process.kill();
      await exited;
    }
    rmSync(this.home, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
  }
}
