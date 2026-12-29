/**
 * Rifà le immagini del README: un repository inventato, un servizio finto e Talea vera.
 *
 * Uso: `npm run pictures`
 */
import { resolve } from 'node:path';
import { type Browser, chromium } from '@playwright/test';
import { TestHosting } from '../../e2e/support/hosting.ts';
import { TestService } from '../../e2e/support/service.ts';
import { prepareGarden, SERVICE, VIEWER } from './garden.ts';

const PICTURES = resolve(import.meta.dirname, '../../docs/images');
const THEMES = ['dark', 'light'] as const;
/** Il percorso vero direbbe su quale PC sono state fatte le immagini. */
const SHOWN_PATH = '~/projects/garden-planner';

const hosting = await TestHosting.start();
const garden = await prepareGarden(hosting);
const service = await TestService.start([garden.parent], hosting.environment);
const browser = await chromium.launch();
try {
  for (const theme of THEMES) {
    await takePicture(browser, theme);
  }
} finally {
  await browser.close();
  await service.stop();
  await hosting.stop();
  await garden.remove();
}

async function takePicture(browser: Browser, theme: (typeof THEMES)[number]): Promise<void> {
  const page = await browser.newPage({
    ignoreHTTPSErrors: true,
    locale: 'en-GB',
    colorScheme: theme,
    viewport: { width: 1360, height: 690 },
    deviceScaleFactor: 2,
  });
  await page.goto(service.signInLink());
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
  await page.getByText(garden.path).evaluate((element, shown) => {
    element.textContent = shown;
  }, SHOWN_PATH);
  if ((await page.locator('body').innerText()).includes(garden.parent)) {
    throw new Error('the picture would show a folder of this computer');
  }
  await page.screenshot({ path: resolve(PICTURES, `graph-${theme}.png`) });
  await page.close();
}
