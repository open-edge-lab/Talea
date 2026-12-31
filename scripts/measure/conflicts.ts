import { setTimeout as wait } from 'node:timers/promises';
import type { Page } from '@playwright/test';
import { detailsOf, openRepository } from '../../e2e/support/interface.ts';
import { TestRepository } from '../../e2e/support/repository.ts';
import { TestWindow } from '../../e2e/support/window.ts';
import { middle, milliseconds, report } from './report.ts';
import { timeOf } from './time-of.ts';

const LINES = 2_000;
const REPETITIONS = 7;
const PAUSE_MS = 700;

/** Due file di duemila righe: uno con venti scontri, e uno in cui le due versioni non hanno nulla in comune. */
const FILES = [
  { name: 'some.ts', clashes: 20, isChanged: (line: number) => line % (LINES / 20) < 10 },
  { name: 'whole.ts', clashes: 1, isChanged: () => true },
];

/** Quanto ci mette ad aprirsi un conflitto grande, e quanto costa scriverci. */
export async function measureConflicts(): Promise<void> {
  const repository = createConflicts();
  const window = await TestWindow.open();
  try {
    const { page } = window;
    await openRepository(page, repository.path);
    await detailsOf(page)
      .getByTitle(/some\.ts$/)
      .waitFor();
    await wait(2 * PAUSE_MS);
    const times = FILES.map((): number[] => []);
    for (let repetition = 0; repetition < REPETITIONS; repetition += 1) {
      for (const [index, { name, clashes }] of FILES.entries()) {
        const file = detailsOf(page).getByTitle(new RegExp(`${name.replace('.', '\\.')}$`));
        const expected = { selector: '.compose-header p', text: `Scontro 1 di ${clashes}` };
        times[index]?.push(await timeOf(file, expected));
        await wait(PAUSE_MS);
      }
    }
    const [some = [], whole = []] = times;
    report('a conflict of 2,000 lines opens in', milliseconds(middle(some)));
    report('  if every line clashes', milliseconds(middle(whole)));
    report('a key in 2,000 lines takes', milliseconds(await measureTyping(page)));
  } finally {
    await window.close();
    await repository.remove();
  }
}

/** Dal tasto al fotogramma dopo, in un pezzo solo di duemila righe. */
async function measureTyping(page: Page): Promise<number> {
  await page.getByRole('button', { name: 'Prendi tutto da main' }).click();
  await page.getByLabel('Risultato dello scontro 1').click();
  await wait(PAUSE_MS);
  await page.evaluate(() => {
    const onKeyDown = () => {
      const started = performance.now();
      requestAnimationFrame(() =>
        setTimeout(() => performance.measure('key', { start: started, end: performance.now() })),
      );
    };
    document.addEventListener('keydown', onKeyDown, true);
  });
  for (const key of 'measured') {
    await page.keyboard.press(key);
    await wait(200);
  }
  const times = await page.evaluate(() =>
    performance.getEntriesByName('key').map(({ duration }) => duration),
  );
  return middle(times);
}

function createConflicts(): TestRepository {
  const repository = new TestRepository('conflitti');
  const write = (who: string) => {
    for (const { name, isChanged } of FILES) {
      const lines = Array.from({ length: LINES }, (_, line) => {
        const author = isChanged(line) === true ? who : 'nobody';
        return `  const value${line} = compute('${author}', ${line}, { area: ${line % 60} });`;
      });
      repository.write(name, `${lines.join('\n')}\n`);
    }
  };
  write('base');
  repository.commit('First commit');
  repository.git(['switch', '--quiet', '--create', 'topic']);
  write('topic');
  repository.commit('Topic');
  repository.git(['switch', '--quiet', 'main']);
  write('main');
  repository.commit('Main');
  try {
    repository.git(['merge', '--quiet', '--no-edit', 'topic']);
  } catch {
    // È ciò che si vuole: `git` si ferma sui conflitti, e risponde con un errore.
    return repository;
  }
  throw new Error('the merge had no conflicts to measure');
}
