import { type ChildProcess, execFileSync, spawn } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { type Browser, chromium, type Page } from '@playwright/test';
import { speakItalian } from './language.ts';
import { isolatedGit, removeFolder, stopWithChildren } from './temporary.ts';

/** Finestra desktop vera, comandata attraverso il protocollo di debug di WebView2. */
export class TestWindow {
  readonly page: Page;
  private readonly process: ChildProcess;
  private readonly browser: Browser;
  /** Cartella dei dati, WebView compresa. */
  readonly home: string;

  private constructor(process: ChildProcess, browser: Browser, page: Page, home: string) {
    this.process = process;
    this.browser = browser;
    this.page = page;
    this.home = home;
  }

  /** `isAsInstalled` lascia la lingua che trova chi apre Talea per la prima volta. Il sistema è sempre in italiano. */
  static async open(
    home = mkdtempSync(join(tmpdir(), 'talea-window-')),
    environment: Readonly<Record<string, string>> = {},
    { isAsInstalled = false } = {},
  ): Promise<TestWindow> {
    const executable =
      process.env.TALEA_DESKTOP_EXE ??
      resolve(import.meta.dirname, '../../target/debug/talea-desktop.exe');
    const port = await freePort();
    const window = spawn(executable, [], {
      env: {
        ...process.env,
        ...isolatedGit(home),
        ...environment,
        TALEA_HOME: home,
        // Profilo proprio, per non toccare quello dell'app installata.
        WEBVIEW2_USER_DATA_FOLDER: join(home, 'webview'),
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --lang=it-IT`,
      },
      stdio: 'inherit',
    });
    const browser = await connect(`http://127.0.0.1:${port}`, window);
    const context = browser.contexts()[0];
    const page = context?.pages()[0] ?? (await context?.waitForEvent('page'));
    if (context === undefined || page === undefined) {
      throw new Error('the window has no page');
    }
    if (isAsInstalled === false) {
      await speakItalian(context);
      // Appena aperta la finestra è ancora vuota: ricaricandola lì si interromperebbe la pagina vera, che sta arrivando.
      await page.waitForURL((url) => url.protocol !== 'about:');
      await page.waitForLoadState();
      await page.reload();
    }
    return new TestWindow(window, browser, page, home);
  }

  /** Identificatore del processo, per misurarne la memoria. */
  get pid(): number {
    const { pid } = this.process;
    if (pid === undefined) {
      throw new Error('the process did not start');
    }
    return pid;
  }

  /** Vero finché il programma non è finito. */
  get isRunning(): boolean {
    return this.process.exitCode === null;
  }

  /** Come premere il pulsante che la chiude: la finestra può ancora chiedere qualcosa. */
  pressClose(): void {
    execFileSync('taskkill', ['/PID', String(this.pid)], { stdio: 'ignore' });
  }

  /** Chiede alla finestra di chiudersi, e aspetta che il programma finisca. */
  async askToClose(): Promise<void> {
    const exited = new Promise((done) => this.process.once('exit', done));
    this.pressClose();
    await exited;
  }

  /** Chiude la finestra conservandone i dati, per poterla riaprire com'era. */
  async stop(): Promise<void> {
    await this.browser.close();
    await stopWithChildren(this.process);
  }

  async close(): Promise<void> {
    await this.stop();
    await removeFolder(this.home);
  }
}

/** Attende che la WebView accetti il collegamento, finché la finestra resta aperta. */
async function connect(address: string, window: ChildProcess): Promise<Browser> {
  const deadline = Date.now() + 30_000;
  while (window.exitCode === null && Date.now() < deadline) {
    const isReady = await fetch(`${address}/json/version`).then(
      (response) => response.ok,
      () => false,
    );
    if (isReady === true) {
      return chromium.connectOverCDP(address);
    }
    await new Promise((done) => setTimeout(done, 200));
  }
  throw new Error(`the window did not open (exit code ${window.exitCode})`);
}

function freePort(): Promise<number> {
  return new Promise((done, fail) => {
    const server = createServer();
    server.once('error', fail);
    server.listen(0, '127.0.0.1', () => {
      const address = server.address();
      server.close(() =>
        typeof address === 'object' && address !== null
          ? done(address.port)
          : fail(new Error('no free port')),
      );
    });
  });
}
