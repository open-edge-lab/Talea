import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent, { type UserEvent } from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { SignInOutcome } from '../generated/api';
import { LanguageProvider } from '../i18n/language';
import { startEngine, type TestEngine } from '../test-engine';
import { account } from '../test-samples';
import { Workspace } from '../workspace/Workspace';

let engine: TestEngine;
beforeEach(() => {
  localStorage.clear();
  engine = startEngine();
});

function show(): UserEvent {
  // Prima della pagina: gli appunti finti li prepara lui.
  const user = userEvent.setup();
  render(
    <LanguageProvider language="it">
      <Workspace transport={engine.transport} shell="browser" />
    </LanguageProvider>,
  );
  return user;
}

const inputs = (name: string) =>
  engine.calls.filter((call) => call.name === name).map((call) => call.input);
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const dialog = async (name: string) => within(await screen.findByRole('dialog', { name }));

/** Un accesso che finisce solo quando lo dice la prova. */
function slowSignIn() {
  let finish: (outcome: SignInOutcome) => void = () => {};
  engine.answer(
    'account.await',
    () =>
      new Promise((done) => {
        finish = done;
      }),
  );
  return (outcome: SignInOutcome) => finish(outcome);
}

async function connectGitHub(user: UserEvent) {
  await user.click(button('Nessun account collegato'));
  await user.click(button('Collega GitHub…'));
  return dialog('Collega GitHub');
}

describe('Accounts', () => {
  it('connects an account with a code, copied before opening the page', async () => {
    const finish = slowSignIn();
    const user = show();
    const form = await connectGitHub(user);
    expect(await form.findByText('ABCD-1234')).toBeDefined();
    expect(form.getByRole('status').textContent).toBe('Aspetto che tu scriva il codice');
    await user.click(form.getByRole('button', { name: 'Copia il codice e apri GitHub' }));
    expect(await navigator.clipboard.readText()).toBe('ABCD-1234');
    expect(inputs('page.open')).toEqual([{ page: { kind: 'sign_in' } }]);
    await waitFor(() =>
      expect(form.getByRole('status').textContent).toBe('Aspetto la conferma da GitHub'),
    );
    expect(inputs('account.await')).toEqual([{ code: 'ABCD-1234' }]);

    engine.answer('account.list', () => [account]);
    finish({ kind: 'connected', account });
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await user.click(await screen.findByRole('button', { name: 'Account collegati' }));
    expect(screen.getByText('Giulia Ferri')).toBeDefined();
    expect(screen.getByText('giulia-ferri, github.com')).toBeDefined();
    // Un altro account sullo stesso server non si può ancora avere.
    expect(screen.queryByRole('button', { name: 'Collega GitHub…' })).toBeNull();
    expect(button('Collega GitLab…')).toBeDefined();
  });

  it('asks for another code when the user said no, or took too long', async () => {
    const finish = slowSignIn();
    const user = show();
    const form = await connectGitHub(user);
    await form.findByText('ABCD-1234');
    finish({ kind: 'refused' });
    expect((await form.findByRole('alert')).textContent).toBe(
      'Su GitHub hai scelto di non dare il permesso.',
    );
    await user.click(form.getByRole('button', { name: 'Chiedi un altro codice' }));
    await form.findByText('ABCD-1234');
    finish({ kind: 'expired' });
    expect((await form.findByRole('alert')).textContent).toContain('non vale più');
    expect(inputs('account.connect')).toHaveLength(2);
  });

  it('gives up when the window is closed', async () => {
    slowSignIn();
    const user = show();
    const form = await connectGitHub(user);
    await form.findByText('ABCD-1234');
    await user.click(form.getByRole('button', { name: 'Non ora' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    await waitFor(() => expect(inputs('account.interrupt')).toHaveLength(1));
  });

  it('explains why there is no code', async () => {
    engine.refuse('account.connect', 'service_unreachable');
    const user = show();
    const form = await connectGitHub(user);
    expect((await form.findByRole('alert')).textContent).toContain('Il servizio non risponde');
    expect(form.getByRole('button', { name: 'Chiedi un altro codice' })).toBeDefined();
  });

  it('connects a server with a personal token', async () => {
    const user = show();
    await user.click(button('Nessun account collegato'));
    await user.click(button('Con un token personale…'));
    const form = await dialog('Collega con un token personale');
    const server = form.getByLabelText(/^Indirizzo/);
    await user.type(server, 'http://gitlab.example.com');
    await user.type(form.getByLabelText('Token personale'), 'secret');
    expect(form.getByText(/^Scrivi l’indirizzo di un server/)).toBeDefined();
    await user.click(form.getByRole('button', { name: 'Collega' }));
    expect(inputs('account.connect_with_token')).toEqual([]);

    await user.clear(server);
    await user.type(server, ' https://gitlab.example.com ');
    engine.refuse('account.connect_with_token', 'account_not_accepted');
    await user.click(form.getByRole('button', { name: 'Collega' }));
    expect((await form.findByRole('alert')).textContent).toContain('non accetta più');
    engine.answer('account.connect_with_token', () => account);
    await user.click(form.getByRole('button', { name: 'Collega' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(inputs('account.connect_with_token').at(-1)).toEqual({
      service: 'gitlab',
      server: 'https://gitlab.example.com',
      token: 'secret',
    });
  });

  it('says when an account must be connected again, and disconnects it', async () => {
    const company = {
      ...account,
      service: 'gitlab',
      server: 'https://gitlab.example.com',
      state: 'not_accepted',
    } as const;
    engine.answer('account.list', () => [company, { ...account, state: 'until_closed' }]);
    const user = show();
    await user.click(await screen.findByRole('button', { name: 'Account collegati' }));
    expect(screen.getByText('Il servizio non lo accetta più.')).toBeDefined();
    expect(screen.getByText(/^Vale finché Talea resta aperta/)).toBeDefined();
    // Quel server non conosce Talea: serve di nuovo un token.
    await user.click(button('Collega di nuovo…'));
    const form = await dialog('Collega con un token personale');
    const server = form.getByLabelText(/^Indirizzo/);
    expect(server instanceof HTMLInputElement && server.value).toBe(company.server);
    await user.click(form.getByRole('button', { name: 'Non ora' }));

    await user.click(button('Account collegati'));
    engine.answer('account.list', () => []);
    await user.click(screen.getByTitle('Scollega giulia-ferri da github.com'));
    expect(inputs('account.disconnect')).toEqual([{ server: 'https://github.com' }]);
    // Talea dimentica il permesso, ma toglierlo può solo l'utente sul sito.
    await user.click(await screen.findByRole('button', { name: 'Apri i permessi su github.com' }));
    const page = { kind: 'permissions', server: 'https://github.com' };
    expect(inputs('page.open')).toEqual([{ page }]);
    expect(await screen.findByRole('button', { name: 'Nessun account collegato' })).toBeDefined();
  });
});
