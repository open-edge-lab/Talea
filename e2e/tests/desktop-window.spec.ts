import { expect, test } from '@playwright/test';
import { TestWindow } from '../support/window.ts';

test('the window can only reach the engine through its own command', async () => {
  const window = await TestWindow.open();
  const { page } = window;
  await expect(page.getByRole('button', { name: 'Scegli cartella…' })).toBeVisible();

  const attempt = (command: string) =>
    page.evaluate(
      (name) =>
        // Il ponte interno di Tauri, lo stesso che userebbe codice estraneo finito nella pagina.
        (
          globalThis as unknown as {
            __TAURI_INTERNALS__: { invoke: (name: string, input: object) => Promise<unknown> };
          }
        ).__TAURI_INTERNALS__
          .invoke(name, {})
          .then(
            () => 'allowed',
            (error: unknown) => String(error),
          ),
      command,
    );

  expect(await attempt('plugin:dialog|save')).toContain('not allowed');
  expect(await attempt('plugin:webview|create_webview_window')).toContain('not allowed');
  await window.close();
});
