import { request as httpRequest } from 'node:https';
import { speakItalian } from '../support/language.ts';
import { repositoryWithChanges } from '../support/repository.ts';
import { TestService } from '../support/service.ts';
import { expect, test } from '../support/shell.ts';

let service: TestService;
test.beforeAll(async () => {
  service = await TestService.start([]);
});
test.afterAll(() => service.stop());

test('a sign-in link works once and leaves the address bar', async ({ page, browser }) => {
  const link = service.signInLink();

  await page.goto(link);
  await expect(page.getByLabel('Cartella del repository')).toBeVisible();
  expect(page.url()).toBe(`${service.url}/`);
  await page.reload();
  await expect(page.getByLabel('Cartella del repository')).toBeVisible();

  const stranger = await browser.newContext({ ignoreHTTPSErrors: true });
  await speakItalian(stranger);
  const second = await stranger.newPage();
  await second.goto(link);
  await expect(second.getByRole('alert')).toContainText('scaduto o è già stato usato');
  await stranger.close();
});

test('without a link the page asks for a new one', async ({ page }) => {
  await page.goto(service.url);
  await expect(page.getByRole('heading', { name: 'Serve un nuovo link' })).toBeVisible();
  await expect(page.getByText('talea open', { exact: true })).toBeVisible();
});

test('requests without a session, from other sites or for other hosts are refused', async () => {
  const call = (headers: Record<string, string>) => status(service, headers);

  expect(await call({})).toBe(401);
  expect(await call({ Authorization: 'Bearer invented' })).toBe(401);
  expect(await call({ Origin: 'https://evil.test' })).toBe(403);
  expect(await call({ Origin: 'https://localhost:3000' })).toBe(403);
  expect(await call({ 'Sec-Fetch-Site': 'cross-site' })).toBe(403);
  expect(await call({ Host: 'evil.test' })).toBe(421);
});

test('folders outside the allowed ones cannot be opened', async ({ page }) => {
  const outside = repositoryWithChanges();
  const inside = repositoryWithChanges();
  const limited = await TestService.start([inside.parent]);

  await page.goto(limited.signInLink());
  await page.getByLabel('Cartella del repository').fill(outside.path);
  await page.getByRole('button', { name: 'Apri', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('fuori da quelle permesse');

  await limited.stop();
  await outside.remove();
  await inside.remove();
});

test('logs never contain sign-in codes or tokens', async ({ page }) => {
  const link = service.signInLink();
  await page.goto(link);
  await expect(page.getByLabel('Cartella del repository')).toBeVisible();
  const token = await page.evaluate(() => sessionStorage.getItem('talea.sessionToken'));
  const code = new URL(link).hash.replace('#code=', '');

  await expect.poll(() => service.logs()).toContain('session started');
  expect(token).not.toBeNull();
  expect(service.logs()).not.toContain(code);
  expect(service.logs()).not.toContain(String(token));
});

/** Chiama un'operazione con intestazioni che un browser non lascerebbe impostare. */
function status(target: TestService, headers: Record<string, string>): Promise<number | undefined> {
  return new Promise((done, fail) => {
    const call = httpRequest(
      `${target.url}/api/operations/app.info`,
      {
        method: 'POST',
        rejectUnauthorized: false,
        headers: { 'Content-Type': 'application/json', ...headers },
      },
      (response) => {
        response.resume();
        done(response.statusCode);
      },
    );
    call.on('error', fail);
    call.end('{}');
  });
}
