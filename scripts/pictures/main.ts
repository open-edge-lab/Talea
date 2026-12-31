/**
 * Rifà le immagini del README e della guida: repository inventati, un servizio finto e Talea vera.
 *
 * Uso: `npm run pictures`
 */
import { resolve } from 'node:path';
import { type Browser, chromium, type Page } from '@playwright/test';
import { TestHosting } from '../../e2e/support/hosting.ts';
import { TestService } from '../../e2e/support/service.ts';
import { prepareConflict } from './conflict.ts';
import { prepareGarden, SERVICE, VIEWER } from './garden.ts';

const PICTURES = resolve(import.meta.dirname, '../../docs/images');
const THEMES = ['dark', 'light'] as const;
type Theme = (typeof THEMES)[number];
const SHOWN_PATH = '~/projects/garden-planner';

const hosting = await TestHosting.start();
const garden = await prepareGarden(hosting);
const conflict = prepareConflict();
const roots = [garden.parent, conflict.parent];
const service = await TestService.start(roots, hosting.environment);
const browser = await chromium.launch();
try {
  for (const theme of THEMES) {
    await takeGraph(browser, theme);
    await takeConflict(browser, theme);
  }
} finally {
  await browser.close();
  await service.stop();
  await hosting.stop();
  await garden.remove();
  await conflict.remove();
}

async function openPage(browser: Browser, theme: Theme): Promise<Page> {
  const page = await browser.newPage({
    ignoreHTTPSErrors: true,
    locale: 'en-GB',
    colorScheme: theme,
    viewport: { width: 1360, height: 690 },
    deviceScaleFactor: 2,
  });
  await page.goto(service.signInLink());
  return page;
}

/** Al posto della cartella vera, che direbbe su quale PC sono state fatte le immagini, una inventata. */
async function save(page: Page, name: string, folder: string): Promise<void> {
  await page.getByText(folder).evaluate((element, shown) => {
    element.textContent = shown;
  }, SHOWN_PATH);
  const text = await page.locator('body').innerText();
  if (roots.some((root) => text.includes(root))) {
    throw new Error('the picture would show a folder of this computer');
  }
  await page.screenshot({ path: resolve(PICTURES, `${name}.png`) });
  await page.close();
}

/** Un'unione da decidere: del primo scontro si sono prese tutte e due le parti. */
async function takeConflict(browser: Browser, theme: Theme): Promise<void> {
  const page = await openPage(browser, theme);
  await page.getByRole('textbox').fill(conflict.path);
  await page.getByRole('button', { name: 'Open', exact: true }).click();
  await page.getByTitle(/config\/zones\.yaml$/).click();
  const take = page.getByRole('checkbox', { name: 'Take these lines' });
  await take.nth(1).check();
  await take.nth(0).check();
  // I colori del codice arrivano un attimo dopo, e il puntatore non deve restare su una casella.
  await page.mouse.move(0, 0);
  await page.waitForTimeout(1500);
  await save(page, `conflict-${theme}`, conflict.path);
}

async function takeGraph(browser: Browser, theme: Theme): Promise<void> {
  const page = await openPage(browser, theme);
  // Per le immagini dopo la prima l'account è già collegato: il servizio è lo stesso.
  if (theme === THEMES[0]) {
    await page.getByRole('button', { name: 'No account connected' }).click();
    await page.getByRole('button', { name: 'Connect GitHub…' }).click();
    const code = (await page.locator('.sign-in-code').textContent()) ?? '';
    await hosting.confirm(SERVICE, code.split(': ').at(-1)?.trim() ?? '', VIEWER);
  }
  await page.getByRole('button', { name: 'Connected accounts' }).waitFor();
  await page.keyboard.press('Escape');
  await page.getByRole('textbox').fill(garden.path);
  await page.getByRole('button', { name: 'Open', exact: true }).click();
  await page.getByRole('option').filter({ hasText: 'Skip a turn after the rain' }).click();
  await page.getByRole('button', { name: /Swap seeds with the neighbours/ }).waitFor();
  const faces = page.getByRole('option').locator('img');
  await faces.first().waitFor();
  // Le altre foto, e i colori del dettaglio.
  await page.waitForTimeout(1500);
  await save(page, `graph-${theme}`, garden.path);
}
