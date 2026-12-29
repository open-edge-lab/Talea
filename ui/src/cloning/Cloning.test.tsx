import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent, { type UserEvent } from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { Cloned, NetworkActivity, Project } from '../generated/api';
import { LanguageProvider } from '../i18n/language';
import { startEngine, type TestEngine } from '../test-engine';
import { account, appInfo, workTree } from '../test-samples';
import { Workspace } from '../workspace/Workspace';

const ADDRESS = 'https://example.com/team/app.git';

let engine: TestEngine;
beforeEach(() => {
  localStorage.clear();
  engine = startEngine();
  engine.answer('repo.recent', () => [{ path: '/work/talea', name: 'talea', openedAt: 0 }]);
});

function show(): UserEvent {
  render(
    <LanguageProvider language="it">
      <Workspace transport={engine.transport} shell="browser" />
    </LanguageProvider>,
  );
  return userEvent.setup();
}

const dialog = async () =>
  within(await screen.findByRole('dialog', { name: 'Clona un repository' }));

/** Apre il dialogo e ci scrive un indirizzo. */
async function ask(user: UserEvent) {
  await user.click(screen.getByRole('button', { name: 'Clona un repository…' }));
  const form = await dialog();
  await waitFor(() => expect(writtenIn(form.getByLabelText('Dentro la cartella'))).toBe('/work'));
  await user.type(form.getByLabelText('Indirizzo'), ADDRESS);
  return form;
}

const project = (path: string, changedAt: number, description = ''): Project => ({
  path,
  description,
  isPrivate: false,
  changedAt,
  address: `https://github.com/${path}.git`,
});

const writtenIn = (field: HTMLElement) => (field instanceof HTMLInputElement ? field.value : null);
const inputs = (name: string) =>
  engine.calls.filter((call) => call.name === name).map((call) => call.input);

/** Un clone che finisce solo quando lo dice la prova. */
function slowClone() {
  let finish: (cloned: Cloned) => void = () => {};
  engine.answer(
    'repo.clone',
    () =>
      new Promise((done) => {
        finish = done;
      }),
  );
  return (cloned: Cloned) => finish(cloned);
}

const activity: NetworkActivity = {
  operation: 'repo.clone',
  remote: 'origin',
  isAutomatic: false,
  transfer: null,
  question: null,
};

describe('Cloning', () => {
  it('proposes a folder beside the last one, and opens what arrives', async () => {
    const user = show();
    const form = await ask(user);
    expect(writtenIn(form.getByLabelText('Con il nome'))).toBe('app');
    expect(form.getByText('Finirà in /work/app')).toBeDefined();
    await user.click(form.getByRole('button', { name: 'Clona' }));
    expect((await screen.findByTestId('head')).textContent).toContain('main');
    expect(inputs('repo.clone')).toEqual([{ address: ADDRESS, folder: '/work/app' }]);
    expect(inputs('repo.open')).toEqual([{ path: '/work/app' }]);
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('chooses among the projects of the connected accounts', async () => {
    engine.answer('account.list', () => [account]);
    engine.answer('project.list', ({ after }) =>
      after === null
        ? { projects: [project('serra/firmware', 1), project('serra/sito', 3)], next: '2' }
        : { projects: [project('serra/ordini', 2, 'Ordini e consegne')], next: null },
    );
    const user = show();
    await user.click(screen.getByRole('button', { name: 'Clona un repository…' }));
    const form = await dialog();
    await form.findByRole('option', { name: /^serra\/ordini/ });
    const names = () => form.getAllByRole('option').map((option) => option.textContent);
    expect(names().map((name) => name?.split(' ')[0])).toEqual([
      expect.stringContaining('serra/sito'),
      expect.stringContaining('serra/ordini'),
      expect.stringContaining('serra/firmware'),
    ]);
    // Cercare non basta: va scelto uno.
    const field = form.getByLabelText('Un tuo progetto, o un indirizzo');
    await user.type(field, 'consegne');
    expect(names()).toHaveLength(1);
    const submit = form.getByRole('button', { name: 'Clona' });
    expect(submit.matches(':disabled')).toBe(true);
    await user.click(form.getByRole('option', { name: /^serra\/ordini/ }));
    expect(form.getByText('Finirà in /work/ordini')).toBeDefined();
    await user.click(form.getByRole('button', { name: 'Chiedi l’approvazione' }));
    const page = { kind: 'permissions', server: 'https://github.com' };
    expect(inputs('page.open')).toEqual([{ page }]);
    await user.click(submit);
    await screen.findByTestId('head');
    const address = 'https://github.com/serra/ordini.git';
    expect(inputs('repo.clone')).toEqual([{ address, folder: '/work/ordini' }]);
  });

  it('still accepts an address when there are projects', async () => {
    engine.answer('account.list', () => [account]);
    const user = show();
    await user.click(screen.getByRole('button', { name: 'Clona un repository…' }));
    const form = await dialog();
    expect(await form.findByText('Nessun tuo progetto con questo nome.')).toBeDefined();
    await user.type(form.getByLabelText('Un tuo progetto, o un indirizzo'), ADDRESS);
    expect(form.queryByRole('listbox')).toBeNull();
    await waitFor(() => expect(form.getByText('Finirà in /work/app')).toBeDefined());
    await user.click(form.getByRole('button', { name: 'Clona' }));
    await screen.findByTestId('head');
    expect(inputs('repo.clone')).toEqual([{ address: ADDRESS, folder: '/work/app' }]);
  });

  it('proposes to connect an account', async () => {
    const user = show();
    const form = await ask(user);
    await user.click(form.getByRole('button', { name: 'GitLab' }));
    const signIn = await screen.findByRole('dialog', { name: 'Collega GitLab' });
    await user.click(within(signIn).getByRole('button', { name: 'Non ora' }));
    // Ciò che era scritto resta.
    expect(writtenIn(form.getByLabelText('Indirizzo'))).toBe(ADDRESS);
  });

  it('keeps the names written by hand', async () => {
    const user = show();
    const form = await ask(user);
    const name = form.getByLabelText('Con il nome');
    await user.clear(name);
    await user.type(name, 'copy');
    const parent = form.getByLabelText('Dentro la cartella');
    await user.clear(parent);
    await user.type(parent, 'D:\\Projects\\');
    await user.type(form.getByLabelText('Indirizzo'), '/');
    expect(form.getByText('Finirà in D:\\Projects\\copy')).toBeDefined();
  });

  it('shows how far it is, answers the server and can be stopped', async () => {
    slowClone();
    const transfer = { phase: 'moving', percent: 40, bytes: 2_000_000 } as const;
    engine.answer('network.read', () => ({ ...activity, transfer }));
    const user = show();
    const form = await ask(user);
    await user.click(form.getByRole('button', { name: 'Clona' }));
    expect(await form.findByText(/^Scarico, 40%, /)).toBeDefined();
    expect(form.getByRole('progressbar', { name: 'Scarico' }).getAttribute('value')).toBe('40');
    expect(form.getByLabelText('Indirizzo').matches(':disabled')).toBe(true);

    const question = { id: 7, about: { kind: 'passphrase', key: 'id_ed25519' } } as const;
    engine.answer('network.read', () => ({ ...activity, question }));
    const asked = await screen.findByRole('dialog', { name: 'La tua chiave SSH è protetta' });
    await user.type(within(asked).getByLabelText('Passphrase'), 'secret');
    await user.click(within(asked).getByRole('button', { name: 'Usa la chiave' }));
    expect(inputs('network.answer')).toEqual([
      { repository: null, question: 7, answer: { kind: 'text', text: 'secret' } },
    ]);

    engine.answer('network.read', () => activity);
    await user.click(form.getByRole('button', { name: 'Interrompi' }));
    expect(inputs('network.interrupt')).toEqual([{ repository: null }]);
  });

  it('says that nothing is left after an interruption, and tries again', async () => {
    engine.refuse('repo.clone', 'change_interrupted');
    const user = show();
    const form = await ask(user);
    await user.click(form.getByRole('button', { name: 'Clona' }));
    expect(await form.findByText('Interrotto: sul disco non è rimasto nulla.')).toBeDefined();
    engine.refuse('repo.clone', 'folder_not_empty');
    await user.click(form.getByRole('button', { name: 'Clona' }));
    expect(await form.findByRole('alert')).toBeDefined();
    expect(writtenIn(form.getByLabelText('Indirizzo'))).toBe(ADDRESS);
    await user.click(form.getByRole('button', { name: 'Non ora' }));
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('explains which files are missing before opening', async () => {
    const files = { kind: 'missing', reason: 'the server of large files is down' } as const;
    engine.answer('repo.clone', ({ folder }) => ({ repository: workTree(folder), files }));
    const user = show();
    const form = await ask(user);
    await user.click(form.getByRole('button', { name: 'Clona' }));
    const told = await screen.findByRole('dialog', { name: 'app c’è, ma mancano dei file' });
    expect(told.textContent).toContain('the server of large files is down');
    expect(inputs('repo.open')).toEqual([]);
    await user.click(within(told).getByRole('button', { name: 'Apri il repository' }));
    expect(await screen.findByTestId('head')).toBeDefined();
  });

  it('warns about a git with known flaws, also from an open repository', async () => {
    const git = { kind: 'available', version: '2.37.2', danger: 'opening' } as const;
    engine.answer('app.info', () => ({ ...appInfo, git }));
    const user = show();
    await user.type(screen.getByLabelText('Cartella del repository'), '/work/talea');
    await user.click(screen.getByRole('button', { name: 'Apri' }));
    await screen.findByTestId('head');
    await user.click(screen.getByTitle('Apri un altro repository'));
    await user.click(screen.getByRole('button', { name: 'Clona un repository…' }));
    expect(await (await dialog()).findByText(/Git 2\.37\.2 ha falle note/)).toBeDefined();
  });
});
