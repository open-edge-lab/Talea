import { execFileSync } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as wait } from 'node:timers/promises';
import type { Page } from '@playwright/test';
import { commitRow, historyOf } from '../../e2e/support/interface.ts';
import { removeFolder } from '../../e2e/support/temporary.ts';
import { TestWindow } from '../../e2e/support/window.ts';
import { memoryOf, memoryOfTree } from './memory.ts';
import { megabytes, middle, milliseconds, report } from './report.ts';
import { SETTLING_MS } from './service.ts';

const SCROLL_MS = 3_000;
/** Più lento di così, a 60 fotogrammi al secondo, ne è stato saltato uno. */
const SLOW_FRAME_MS = 25;
const COMMITS = 5;
const OPENINGS = 5;

/** Peso e tempi della finestra desktop, dal clic dell'utente a ciò che vede. */
export async function measureWindow(path: string): Promise<void> {
  const first = await openWindow('window, first start');
  await first.stop();
  const window = await openWindow('window, next starts', first.home);
  try {
    await wait(SETTLING_MS);
    reportMemory('window memory at rest', window);
    await openRepository(window.page, path);
    await measureScrolling(window.page);
    await wait(SETTLING_MS);
    reportMemory('window memory with repository', window);
  } finally {
    await window.close();
  }
}

/**
 * Quanto ci mette un repository a comparire. La prima lettura avviene una volta sola per ogni avvio:
 * per ripeterla serve ogni volta una finestra nuova.
 */
export async function measureOpenings(path: string): Promise<void> {
  const openings: Opening[] = [];
  while (openings.length < OPENINGS) {
    openings.push(await openInNewWindow(path));
  }
  report('first rows after the click', milliseconds(middle(openings.map(({ rows }) => rows))));
  report('whole history after the click', milliseconds(middle(openings.map(({ all }) => all))));
}

async function openInNewWindow(path: string): Promise<Opening> {
  const window = await TestWindow.open();
  try {
    await window.page.getByRole('button').first().waitFor();
    await wait(1000);
    return await openRepository(window.page, path);
  } finally {
    await window.close();
  }
}

/** Quanto ci mette a comparire un commit fatto da un altro programma. */
export async function measureLiveCommits(path: string): Promise<void> {
  const parent = mkdtempSync(join(tmpdir(), 'talea-measure-'));
  // Una copia che prende in prestito i commit dell'originale: il repository indicato non si tocca.
  const copy = join(parent, 'copy');
  execFileSync('git', ['clone', '--quiet', '--shared', '--no-checkout', path, copy]);
  const git = (...args: readonly string[]) =>
    execFileSync('git', args, { cwd: copy, encoding: 'utf8', windowsHide: true }).trim();
  const window = await TestWindow.open();
  try {
    await openRepository(window.page, copy);
    const times: number[] = [];
    for (let number = 1; number <= COMMITS; number += 1) {
      const message = `Live commit ${number}`;
      const identity = ['-c', 'user.name=Measure', '-c', 'user.email=measure@example.com'];
      // Senza `git commit`: in un clone parziale mancano i file che vorrebbe controllare.
      const commit = git(...identity, 'commit-tree', 'HEAD^{tree}', '-p', 'HEAD', '-m', message);
      git('update-ref', 'HEAD', commit);
      const committed = performance.now();
      await commitRow(window.page, message).waitFor();
      times.push(performance.now() - committed);
      await wait(1000);
    }
    report('commit made elsewhere, shown after', milliseconds(middle(times)));
  } finally {
    await window.close();
    await removeFolder(parent);
  }
}

async function openWindow(name: string, home?: string): Promise<TestWindow> {
  const started = performance.now();
  const window = await TestWindow.open(home);
  await window.page.getByRole('button').first().waitFor();
  report(name, milliseconds(performance.now() - started));
  return window;
}

/** Tempi dal clic, in millisecondi. */
interface Opening {
  /** Prime righe disegnate sullo schermo. */
  readonly rows: number;
  /** Tutta la storia letta. */
  readonly all: number;
}

/** Apre un repository. I tempi si prendono nella pagina: misurarli da fuori li falserebbe. */
async function openRepository(page: Page, path: string): Promise<Opening> {
  await page.getByRole('textbox').fill(path);
  return page.evaluate(
    () =>
      new Promise<Opening>((done) => {
        let rows: number | null = null;
        const started = performance.now();
        const look = () => {
          const elapsed = performance.now() - started;
          if (rows === null && document.querySelectorAll('[role=option]').length > 1) {
            rows = elapsed;
          }
          if (rows !== null && document.querySelector('[role=listbox][aria-busy=false]') !== null) {
            done({ rows, all: elapsed });
          } else {
            requestAnimationFrame(look);
          }
        };
        document.querySelector<HTMLButtonElement>('form button[type=submit]')?.click();
        requestAnimationFrame(look);
      }),
  );
}

function reportMemory(name: string, window: TestWindow): void {
  report(`${name}, all`, megabytes(memoryOfTree(window.pid)));
  report(`${name}, Talea`, megabytes(memoryOf(window.pid)));
}

/** Scorre la storia un tratto per fotogramma, come farebbe una rotella che non si ferma. */
async function measureScrolling(page: Page): Promise<void> {
  const frames = await historyOf(page).evaluate(
    (element, duration) =>
      new Promise<readonly number[]>((done) => {
        const times: number[] = [];
        const started = performance.now();
        let previous = started;
        const step = (now: number) => {
          times.push(now - previous);
          previous = now;
          element.scrollTop += 60;
          if (now - started < duration) {
            requestAnimationFrame(step);
          } else {
            done(times.slice(1));
          }
        };
        requestAnimationFrame(step);
      }),
    SCROLL_MS,
  );
  const slow = frames.filter((time) => time > SLOW_FRAME_MS).length;
  report('scrolling, typical frame', `${middle(frames).toFixed(1)} ms`);
  report('scrolling, slow frames', `${slow} of ${frames.length}`);
}
