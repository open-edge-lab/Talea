import { setTimeout as wait } from 'node:timers/promises';
import type { Locator, Page } from '@playwright/test';
import { detailsOf, openRepository } from '../../e2e/support/interface.ts';
import { TestRepository } from '../../e2e/support/repository.ts';
import { TestWindow } from '../../e2e/support/window.ts';
import { middle, milliseconds, report } from './report.ts';

const FILES = 5_000;
const FOLDERS = 100;
const REPETITIONS = 5;
/** Il tempo che Talea finisca di rileggere: una persona non fa due clic nello stesso istante. */
const PAUSE_MS = 700;
/** Più di quanto si riesce a scrivere in un comando: circa due schermate di codice. */
const CONTENT = 'a line of this file, as long as a line usually is\n'.repeat(60);

/** Quanto ci mettono le modifiche a comparire, dal clic, in un repository con migliaia di file. */
export async function measureChanges(): Promise<void> {
  const repository = createRepository();
  await measureReference(repository);
  const window = await TestWindow.open();
  try {
    const { page } = window;
    await openRepository(page, repository.path);
    await detailsOf(page).getByRole('heading', { name: 'Modifiche locali' }).waitFor();
    await wait(PAUSE_MS);
    const measures = await measureAll(page);
    report('a file is staged after', milliseconds(middle(measures.stage)));
    report('a commit is in the graph after', milliseconds(middle(measures.commit)));
    report('a commit is undone after', milliseconds(middle(measures.undo)));
    report('a merge is in the graph after', milliseconds(middle(measures.merge)));
  } finally {
    await window.close();
    await repository.remove();
  }
}

type Measures = Readonly<Record<'stage' | 'commit' | 'undo' | 'merge', readonly number[]>>;

async function measureAll(page: Page): Promise<Measures> {
  const [stage, commit, undo, merge]: number[][] = [[], [], [], []];
  const details = detailsOf(page);
  const undoing = page.getByRole('button', { name: 'Annulla' }).first();
  const row = (text: string) => ({ selector: '[role=option]', text });
  for (let number = 0; number < REPETITIONS; number += 1) {
    const file = nameOf(number);
    // I comandi di un file compaiono quando ci si passa sopra.
    const name = details.getByTitle(new RegExp(`${file}$`));
    await name.hover();
    const staging = details.getByRole('button', { name: `Metti in stage: ${file}` });
    const unstaging = { selector: `[aria-label="Togli dallo stage: ${file}"]`, text: '' };
    stage?.push(await timeOf(staging, unstaging));
    await wait(PAUSE_MS);
    const subject = `Measured commit ${number}`;
    await details.getByLabel('Titolo del commit').fill(subject);
    const committing = details.getByRole('button', { name: /^Commit di/ });
    commit?.push(await timeOf(committing, row(subject)));
    await wait(PAUSE_MS);
    undo?.push(await timeOf(undoing, row(subject), 'disappears'));
    await wait(PAUSE_MS);
    await name.hover();
    await details.getByRole('button', { name: `Togli dallo stage: ${file}` }).click();
    await details.getByLabel('Titolo del commit').fill('');
    await wait(PAUSE_MS);
  }
  const references = page.getByRole('navigation', { name: 'Riferimenti' });
  for (let number = 0; number < REPETITIONS; number += 1) {
    await references.getByTitle('topic').click({ button: 'right' });
    const merging = page.getByRole('menuitem', { name: /^Unisci topic/ });
    merge?.push(await timeOf(merging, row("Merge branch 'topic'")));
    await wait(PAUSE_MS);
    await undoing.click();
    await wait(2 * PAUSE_MS);
  }
  return { stage: stage ?? [], commit: commit ?? [], undo: undo ?? [], merge: merge ?? [] };
}

/** Ciò che ci si aspetta di vedere: un elemento, se serve con un testo. */
interface Expected {
  readonly selector: string;
  readonly text: string;
}

/**
 * Millisecondi dal clic a quando una cosa compare, o sparisce. Si misurano nella pagina, un fotogramma
 * alla volta: farlo da fuori li falserebbe.
 */
async function timeOf(
  button: Locator,
  expected: Expected,
  change: 'appears' | 'disappears' = 'appears',
): Promise<number> {
  return button.evaluate(
    (element, { selector, text, isWanted }) =>
      new Promise<number>((done) => {
        const isThere = () =>
          [...document.querySelectorAll(selector)].some((found) =>
            (found.textContent ?? '').includes(text),
          );
        const started = performance.now();
        const look = () => {
          if (isThere() === isWanted) {
            done(performance.now() - started);
          } else {
            requestAnimationFrame(look);
          }
        };
        (element as HTMLElement).click();
        requestAnimationFrame(look);
      }),
    { ...expected, isWanted: change === 'appears' },
  );
}

/** Quanto ci mette git da solo a fare la stessa unione. */
async function measureReference(repository: TestRepository): Promise<void> {
  const times: number[] = [];
  for (let repetition = 0; repetition < REPETITIONS; repetition += 1) {
    const started = performance.now();
    repository.git(['merge', '--quiet', '--no-ff', '--no-edit', 'topic']);
    times.push(performance.now() - started);
    repository.git(['reset', '--quiet', '--merge', 'HEAD~1']);
  }
  report('reference: the same merge with git', milliseconds(middle(times)));
}

/** Migliaia di file, qualcuno modificato, e un branch da unire che ne cambia altri. */
function createRepository(): TestRepository {
  const repository = new TestRepository('misure');
  // Git per Windows lo accende su ogni PC, con una configurazione che le prove non leggono.
  repository.git(['config', 'core.fscache', 'true']);
  for (let number = 0; number < FILES; number += 1) {
    repository.write(nameOf(number), `${number}\n${CONTENT}`);
  }
  repository.commit('First commit');
  const change = (numbers: readonly number[], text: string) => {
    for (const number of numbers) {
      repository.write(nameOf(number), `${text}\n${CONTENT}`);
    }
  };
  repository.git(['switch', '--quiet', '--create', 'topic']);
  change(someFiles(10), 'topic');
  repository.commit('Topic');
  repository.git(['switch', '--quiet', 'main']);
  change(someFiles(20), 'main');
  repository.commit('Main');
  change([...Array(REPETITIONS).keys()], 'mine');
  return repository;
}

/** Venti file in cinque cartelle vicine, come in una modifica normale. */
function someFiles(firstFolder: number): readonly number[] {
  return Array.from({ length: 20 }, (_, index) => {
    const [folder, file] = [firstFolder + (index % 5), Math.floor(index / 5)];
    return folder + file * FOLDERS;
  });
}

function nameOf(number: number): string {
  const folder = String(number % FOLDERS).padStart(3, '0');
  return `folder-${folder}/file-${String(number).padStart(5, '0')}.txt`;
}
