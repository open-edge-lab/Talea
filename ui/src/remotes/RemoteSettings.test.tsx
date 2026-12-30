import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent, { type UserEvent } from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import { LanguageProvider } from '../i18n/language';
import { startEngine, type TestEngine } from '../test-engine';
import { Workspace } from '../workspace/Workspace';

let engine: TestEngine;
beforeEach(() => {
  engine = startEngine();
});

async function open(): Promise<UserEvent> {
  render(
    <LanguageProvider language="it">
      <Workspace transport={engine.transport} shell="browser" />
    </LanguageProvider>,
  );
  const user = userEvent.setup();
  await user.type(screen.getByLabelText('Cartella del repository'), '/work/talea');
  await user.click(screen.getByRole('button', { name: 'Apri' }));
  await screen.findByTestId('head');
  return user;
}

const inputs = (name: string) =>
  engine.calls.filter((call) => call.name === name).map((call) => call.input);

/** Sceglie una voce dal menu di `origin`. */
async function choose(user: UserEvent, entry: string) {
  const origin = await screen.findByRole('button', { name: /^origin/ });
  await user.pointer({ keys: '[MouseRight]', target: origin });
  await user.click(await screen.findByRole('menuitem', { name: new RegExp(entry) }));
  return screen.findByRole('dialog');
}

describe('Settings of remotes', () => {
  it('adds one, and downloads what it contains', async () => {
    const user = await open();
    await user.click(await screen.findByRole('button', { name: 'Aggiungi un remoto' }));
    const dialog = within(await screen.findByRole('dialog'));
    await user.type(dialog.getByLabelText(/^Nome/), 'Origin');
    expect(dialog.getByText(/^Esiste già/)).toBeDefined();
    await user.clear(dialog.getByLabelText(/^Nome/));
    await user.type(dialog.getByLabelText(/^Nome/), 'fork');
    const address = dialog.getByLabelText(/^Indirizzo/);
    await user.type(address, 'ext::sh -c x');
    expect(dialog.getByText('Questo non è l’indirizzo di un repository.')).toBeDefined();
    await user.clear(address);
    await user.type(address, ' ../fork.git ');
    await user.click(dialog.getByRole('button', { name: 'Aggiungi e scarica' }));
    await waitFor(() => expect(inputs('remote.fetch').at(-1)).toMatchObject({ remote: 'fork' }));
    expect(inputs('remote.add')).toEqual([
      { repository: expect.anything(), name: 'fork', address: '../fork.git' },
    ]);
  });

  it('changes an address without showing the password it had', async () => {
    const url = 'https://***@example.com/a.git';
    const remote = { name: 'origin', url, sendsTo: [url], updatesBranches: false };
    engine.answer('remote.list', () => ({
      remotes: [remote],
      current: 'origin',
      sending: null,
      leftOut: [],
    }));
    const user = await open();
    const dialog = within(await choose(user, 'Cambia indirizzo'));
    const address = dialog.getByLabelText(/^Indirizzo/) as HTMLInputElement;
    expect(address.value).toBe('https://example.com/a.git');
    expect(dialog.getByText(/conteneva una password/)).toBeDefined();
    await user.clear(address);
    await user.type(address, 'https://example.com/b.git');
    await user.click(dialog.getByRole('button', { name: 'Cambia' }));
    await screen.findByText('Indirizzo di origin cambiato');
    expect(inputs('remote.change_url')).toMatchObject([{ address: 'https://example.com/b.git' }]);
  });

  it('renames and removes one', async () => {
    const user = await open();
    const renaming = within(await choose(user, 'Rinomina'));
    await user.clear(renaming.getByLabelText('Nuovo nome'));
    await user.type(renaming.getByLabelText('Nuovo nome'), 'upstream');
    await user.click(renaming.getByRole('button', { name: 'Rinomina' }));
    await screen.findByText('Ora il remoto si chiama upstream');
    const removing = within(await choose(user, 'Rimuovi'));
    await user.click(removing.getByRole('button', { name: 'Rimuovi' }));
    await screen.findByText('Remoto origin rimosso da questo repository');
    expect(inputs('remote.remove')).toMatchObject([{ name: 'origin' }]);
  });

  it('chooses what a branch follows', async () => {
    const user = await open();
    const branch = (await screen.findAllByRole('button', { name: 'main' }))[0];
    await user.pointer({ keys: '[MouseRight]', target: branch as Element });
    await user.click(await screen.findByRole('menuitem', { name: /Scegli che cosa segue/ }));
    const dialog = within(await screen.findByRole('dialog'));
    await user.selectOptions(dialog.getByLabelText('Branch remoto'), 'Nessuno');
    await user.click(dialog.getByRole('button', { name: 'Segui' }));
    await screen.findByText('Ho cambiato il branch remoto che main segue');
    expect(inputs('branch.follow')).toMatchObject([{ name: 'main', followed: null }]);
  });
});
