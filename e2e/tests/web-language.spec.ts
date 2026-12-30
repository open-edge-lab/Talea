import { expect, test } from '@playwright/test';
import { TestService } from '../support/service.ts';

// Il sistema è in italiano, come in tutte le prove, ma qui nessuno ha ancora scelto una lingua.
test('starts in English, and remembers the language that was chosen', async ({ page }) => {
  const service = await TestService.start([]);
  try {
    await page.goto(service.signInLink());
    await expect(page.getByLabel('Repository folder')).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');

    await page.getByRole('button', { name: 'Settings' }).click();
    await page.getByLabel('Language').selectOption('Italiano');
    const settings = page.getByRole('dialog', { name: 'Impostazioni' });
    await settings.getByRole('button', { name: 'Chiudi' }).click();
    await expect(settings).toBeHidden();
    await expect(page.getByLabel('Cartella del repository')).toBeVisible();

    await page.reload();
    await expect(page.getByLabel('Cartella del repository')).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('lang', 'it');
  } finally {
    await service.stop();
  }
});

test('changes theme at once, and remembers it', async ({ page }) => {
  const service = await TestService.start([]);
  const background = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  try {
    await page.emulateMedia({ colorScheme: 'light' });
    await page.goto(service.signInLink());
    await page.getByRole('button', { name: 'Settings' }).click();
    const light = await background();
    await page.getByLabel('Appearance').selectOption('Dark');
    await expect.poll(background).not.toBe(light);
    const dark = await background();

    await page.reload();
    await expect(page.getByRole('button', { name: 'Settings' })).toBeVisible();
    expect(await background()).toBe(dark);
  } finally {
    await service.stop();
  }
});
