/**
 * Misura peso e tempi di Talea, da confrontare con gli obiettivi delle fasi.
 *
 * Uso, dopo aver compilato le versioni definitive:
 *
 *     npm run measure -- <cartella di un repository>
 */
import { execFileSync } from 'node:child_process';
import { existsSync, statSync } from 'node:fs';
import { request } from 'node:https';
import { resolve } from 'node:path';
import { setTimeout as wait } from 'node:timers/promises';
import { TestService } from '../e2e/support/service.ts';
import { TestWindow } from '../e2e/support/window.ts';

const REPETITIONS = 15;
/** Tempo perché memoria e connessioni si assestino prima di misurare. */
const SETTLING_MS = 4_000;
const RELEASE = resolve(import.meta.dirname, '../target/release');
const SUFFIX = process.platform === 'win32' ? '.exe' : '';

const [repository] = process.argv.slice(2);
if (repository === undefined || existsSync(repository) === false) {
  throw new Error('usage: npm run measure -- <repository folder>');
}

process.env.TALEA_EXE = resolve(RELEASE, `talea${SUFFIX}`);
process.env.TALEA_DESKTOP_EXE = resolve(RELEASE, `talea-desktop${SUFFIX}`);

report('talea executable', megabytes(statSync(process.env.TALEA_EXE).size));
report('desktop executable', megabytes(statSync(process.env.TALEA_DESKTOP_EXE).size));
await measureReference(resolve(repository));
await measureService(resolve(repository));
if (process.platform === 'win32') {
  await measureWindow(resolve(repository));
}

async function measureService(path: string): Promise<void> {
  const started = performance.now();
  const service = await TestService.start(path);
  report('service start', milliseconds(performance.now() - started));
  try {
    await wait(SETTLING_MS);
    report('service memory after start', megabytes(memoryOfTree(service.pid)));

    const code = new URL(service.signInLink()).hash.replace('#code=', '');
    const grant = await post(service.url, '/api/session', { code }, null);
    const sessionToken = textOf(grant, 'sessionToken');
    const call = (operation: string, input: object) =>
      post(service.url, `/api/operations/${operation}`, input, sessionToken);
    report('repo.open', await median(() => call('repo.open', { path })));
    const id = textOf(await call('repo.open', { path }), 'id');
    report('repo.status', await median(() => call('repo.status', { repository: id })));

    await wait(SETTLING_MS);
    report('service memory after use', megabytes(memoryOfTree(service.pid)));
  } finally {
    await service.stop();
  }
}

async function measureWindow(path: string): Promise<void> {
  const first = await openWindow('window, first start');
  await first.stop();
  const window = await openWindow('window, next starts', first.home);
  try {
    await wait(SETTLING_MS);
    report('window memory, WebView included', megabytes(memoryOfTree(window.pid)));
    report('window memory, Talea only', megabytes(memoryOf([window.pid])));

    await window.page.getByRole('textbox').fill(path);
    const clicked = performance.now();
    await window.page.locator('form button[type=submit]').click();
    await window.page.getByTestId('head').waitFor();
    report('window, repository shown', milliseconds(performance.now() - clicked));
  } finally {
    await window.close();
  }
}

async function openWindow(name: string, home?: string): Promise<TestWindow> {
  const started = performance.now();
  const window = await TestWindow.open(home);
  await window.page.getByRole('button').first().waitFor();
  report(name, milliseconds(performance.now() - started));
  return window;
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

async function median(action: () => Promise<unknown>): Promise<string> {
  const times: number[] = [];
  for (let repetition = 0; repetition < REPETITIONS; repetition += 1) {
    const started = performance.now();
    await action();
    times.push(performance.now() - started);
  }
  times.sort((first, second) => first - second);
  return milliseconds(times[Math.floor(times.length / 2)] ?? Number.NaN);
}

function post(
  url: string,
  path: string,
  body: object,
  token: string | null,
): Promise<Record<string, unknown>> {
  return new Promise((done, fail) => {
    const headers = {
      'Content-Type': 'application/json',
      ...(token === null ? {} : { Authorization: `Bearer ${token}` }),
    };
    const call = request(
      `${url}${path}`,
      { method: 'POST', rejectUnauthorized: false, headers },
      (response) => {
        const chunks: Buffer[] = [];
        response.on('data', (chunk: Buffer) => chunks.push(chunk));
        response.on('end', () => {
          const text = Buffer.concat(chunks).toString('utf8');
          if (response.statusCode === 200) {
            done(JSON.parse(text));
          } else {
            fail(new Error(`${path} answered ${response.statusCode}: ${text}`));
          }
        });
      },
    );
    call.on('error', fail);
    call.end(JSON.stringify(body));
  });
}

function textOf(answer: Record<string, unknown>, field: string): string {
  const value = answer[field];
  if (typeof value !== 'string') {
    throw new Error(`the answer has no ${field}`);
  }
  return value;
}

/** Memoria privata, in byte, di un processo e di tutti i suoi discendenti. */
function memoryOfTree(root: number): number {
  const parents = new Map(processes().map(({ pid, parent }) => [pid, parent]));
  const belongs = (pid: number): boolean => {
    const parent = parents.get(pid);
    return pid === root || (parent !== undefined && parent !== pid && belongs(parent));
  };
  return memoryOf([...parents.keys()].filter(belongs));
}

function memoryOf(pids: readonly number[]): number {
  const wanted = new Set(pids);
  return processes()
    .filter(({ pid }) => wanted.has(pid))
    .reduce((total, { bytes }) => total + bytes, 0);
}

interface ProcessInfo {
  readonly pid: number;
  readonly parent: number;
  readonly bytes: number;
}

function processes(): readonly ProcessInfo[] {
  const [program, args, unit] =
    process.platform === 'win32'
      ? [
          'powershell.exe',
          [
            '-NoProfile',
            '-Command',
            'Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,PrivatePageCount | ForEach-Object { "$($_.ProcessId) $($_.ParentProcessId) $($_.PrivatePageCount)" }',
          ],
          1,
        ]
      : ['ps', ['-A', '-o', 'pid=,ppid=,rss='], 1024];
  return execFileSync(program as string, args as string[], { encoding: 'utf8', windowsHide: true })
    .trim()
    .split('\n')
    .map((line) => {
      const [pid = 0, parent = 0, amount = 0] = line.trim().split(/\s+/).map(Number);
      return { pid, parent, bytes: amount * (unit as number) };
    });
}

function megabytes(bytes: number): string {
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

function milliseconds(duration: number): string {
  return `${duration.toFixed(0)} ms`;
}

function report(name: string, value: string): void {
  process.stdout.write(`${name.padEnd(34)} ${value.padStart(10)}\n`);
}
