import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { detailsOf, openRepository } from '../support/interface.ts';
import { TestRepository } from '../support/repository.ts';
import { expect, test } from '../support/shell.ts';
import { TestWindow } from '../support/window.ts';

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

test('the window finishes a running change before closing', async ({ desktopWindow }) => {
  const lines = (first: string, last: string) => `${first}\n2\n3\n4\n5\n6\n7\n${last}\n`;
  const repository = new TestRepository('chiusura');
  try {
    repository.write('shared.txt', lines('1', '8'));
    repository.commit('First');
    repository.git(['switch', '--quiet', '--create', 'topic']);
    repository.write('shared.txt', lines('topic', '8'));
    repository.commit('Topic');
    repository.write('shared.txt', lines('topic', 'mine'));
    // Il cambio di branch dura a lungo: nel frattempo le modifiche locali sono da parte.
    repository.hook('post-checkout', 'touch ../running; sleep 2; exit 0');
    const { page } = desktopWindow;
    await openRepository(page, repository.path);
    const references = page.getByRole('navigation', { name: 'Riferimenti' });
    await references.getByTitle('main', { exact: true }).dblclick();
    await page.getByRole('button', { name: 'Mi fido, procedi' }).click();
    await page.getByRole('button', { name: 'Mettile da parte e procedi' }).click();
    await expect.poll(() => existsSync(join(repository.parent, 'running'))).toBe(true);
    expect(repository.read(['stash', 'list'])).not.toBe('');

    await desktopWindow.askToClose();

    expect(repository.read(['branch', '--show-current'])).toBe('main');
    const content = readFileSync(join(repository.path, 'shared.txt'), 'utf8');
    expect(content).toBe(lines('1', 'mine'));
    expect(repository.read(['stash', 'list'])).toBe('');
  } finally {
    await repository.remove();
  }
});

test('the window asks before closing on a conflict half composed', async ({ desktopWindow }) => {
  const repository = new TestRepository('bozza');
  try {
    repository.write('plan.txt', 'first\n');
    repository.commit('First');
    repository.git(['switch', '--quiet', '--create', 'topic']);
    repository.write('plan.txt', 'topic\n');
    repository.commit('Topic');
    repository.git(['switch', '--quiet', 'main']);
    repository.write('plan.txt', 'main\n');
    repository.commit('Main');
    // Si ferma sul conflitto.
    expect(() => repository.git(['merge', '--quiet', 'topic'])).toThrow();
    const { page } = desktopWindow;
    await openRepository(page, repository.path);
    await detailsOf(page)
      .getByTitle(/: plan.txt$/)
      .click();
    const editor = page.getByRole('region', { name: 'Editor dei conflitti' });
    await editor.getByRole('button', { name: 'Prendi tutto da topic' }).click();
    await expect(detailsOf(page).getByText('Bozza non salvata')).toBeVisible();

    desktopWindow.pressClose();
    // La domanda è del sistema: da qui si vede solo che Talea resta aperta.
    await page.waitForTimeout(1500);
    expect(desktopWindow.isRunning).toBe(true);
    await expect(editor.getByLabel('Risultato dello scontro 1')).toHaveValue('topic');

    // Senza più nulla da perdere si chiude subito.
    await editor.getByRole('button', { name: 'Ricomincia' }).click();
    await expect(detailsOf(page).getByText('Bozza non salvata')).toBeHidden();
    await desktopWindow.askToClose();
  } finally {
    await repository.remove();
  }
});

test('the window starts in English, and remembers the language that was chosen', async () => {
  const first = await TestWindow.open(undefined, {}, { isAsInstalled: true });
  let window = first;
  try {
    await expect(window.page.getByLabel('Repository folder')).toBeVisible();
    await window.page.getByRole('button', { name: 'Settings' }).click();
    await window.page.getByLabel('Language').selectOption('Italiano');
    await expect(window.page.getByRole('dialog', { name: 'Impostazioni' })).toBeVisible();
    await window.askToClose();

    window = await TestWindow.open(first.home, {}, { isAsInstalled: true });
    await expect(window.page.getByLabel('Cartella del repository')).toBeVisible();
  } finally {
    await window.close();
  }
});
