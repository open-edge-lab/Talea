import { expect, test } from '../support/shell.ts';

test('the window can only reach the engine through its own command', async ({ desktopWindow }) => {
  const { page } = desktopWindow;
  await expect(page.getByRole('button', { name: 'Scegli cartella…' })).toBeVisible();

  // Il ponte interno di Tauri, lo stesso che userebbe codice estraneo finito nella pagina.
  const attempt = (command: string) =>
    page.evaluate(
      (name) =>
        (
          globalThis as unknown as {
            __TAURI_INTERNALS__: { invoke: (name: string, input: object) => Promise<unknown> };
          }
        ).__TAURI_INTERNALS__
          .invoke(name, { name: 'app.info', input: {} })
          .then(
            () => 'allowed',
            (error: unknown) => String(error),
          ),
      command,
    );

  expect(await attempt('call_operation')).toBe('allowed');
  for (const command of [
    'plugin:dialog|save',
    'plugin:event|listen',
    'plugin:webview|create_webview_window',
    'plugin:window|close',
  ]) {
    expect(await attempt(command), command).toContain('not allowed');
  }
});
