import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent, { type UserEvent } from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { LeftOutName, NetworkActivity, QuestionAbout } from '../generated/api';
import { LanguageProvider } from '../i18n/language';
import { startEngine, type TestEngine } from '../test-engine';
import { Workspace } from '../workspace/Workspace';

const activity: NetworkActivity = {
  operation: 'remote.fetch',
  remote: 'origin',
  isAutomatic: false,
  transfer: { phase: 'moving', percent: 42, bytes: 1_200_000 },
  question: null,
};

let engine: TestEngine;
/** Conclude il fetch chiesto dall'utente, che se no resta in corso. */
let finish: () => void;
beforeEach(() => {
  engine = startEngine();
  engine.answer('remote.fetch', ({ isAutomatic }) =>
    isAutomatic === true
      ? 'skipped'
      : new Promise((resolve) => {
          finish = () => resolve('done');
        }),
  );
});

async function open() {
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

const sent = (name: string) => engine.calls.filter((call) => call.name === name);
const button = (name: string | RegExp) => screen.getByRole('button', { name, hidden: true });
const fetch = async (user: UserEvent) => {
  await user.click(button('Altri modi di ricevere'));
  await user.click(screen.getByRole('menuitem', { name: /Scarica senza unire/ }));
};

describe('Fetch', () => {
  it('shows how it goes in its button, and can be interrupted', async () => {
    const user = await open();
    engine.answer('network.read', () => activity);
    await fetch(user);
    await screen.findByText('Scarico 42%');
    await user.click(button('Interrompi'));
    expect(sent('network.interrupt')).toHaveLength(1);
    finish();
    await screen.findByText('Scaricato: branch e file non sono cambiati.');
    expect(button('Pull').hasAttribute('disabled')).toBe(false);
    expect(screen.queryByRole('button', { name: 'Interrompi' })).toBeNull();
  });

  it('says when a branch could not be written', async () => {
    const user = await open();
    engine.answer('remote.fetch', () => 'done');
    const busy = { remote: 'origin', name: 'topic', isTag: false, why: { kind: 'not_written' } };
    engine.answer('remote.list', () => ({
      remotes: [],
      current: null,
      sending: null,
      leftOut: [
        busy,
        { ...busy, name: 'fix' },
        { ...busy, name: 'v1', isTag: true },
      ] as LeftOutName[],
    }));
    await fetch(user);
    await screen.findByText(
      'Scaricato: branch e file non sono cambiati. 2 branch non sono aggiornati: il perché è accanto al remoto.',
    );
  });

  it('says why it failed, and tries again', async () => {
    const user = await open();
    engine.refuse('remote.fetch', 'remote_unreachable');
    await fetch(user);
    await screen.findByText('Il server non risponde, oppure la connessione è caduta.');
    engine.answer('remote.fetch', () => 'done');
    await user.click(button('Riprova'));
    await screen.findByText('Scaricato: branch e file non sono cambiati.');
  });

  it('checks by itself without saying anything', async () => {
    engine.refuse('remote.fetch', 'remote_unreachable');
    await open();
    await waitFor(() => expect(sent('remote.fetch')).toHaveLength(1));
    expect(sent('remote.fetch')[0]?.input).toMatchObject({ isAutomatic: true });
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('says which branches this computer cannot keep, even when nothing else has changed', async () => {
    engine.answer('remote.fetch', () => 'done');
    const remotes = [
      { name: 'origin', url: '../a.git', sendsTo: ['../a.git'], updatesBranches: false },
    ];
    const known = { remotes, current: 'origin', sending: null };
    engine.answer('remote.list', () => ({
      ...known,
      // Lo si sa solo dopo essersi collegati.
      leftOut:
        sent('remote.fetch').length === 0
          ? []
          : [
              {
                remote: 'origin',
                name: 'Main',
                isTag: false,
                why: { kind: 'same_file', other: 'main' },
              },
              { remote: 'origin', name: 'aux', isTag: true, why: { kind: 'not_allowed' } },
            ],
    }));
    await open();
    const row = await screen.findByRole('button', { name: 'origin 2 non scaricati' });
    expect(row.title).toBe(
      [
        '../a.git',
        '“Main” non si scarica: su questo computer si confonde con “main”. Per vederli tutti e due, uno va rinominato nel remoto.',
        'Il tag “aux” non si scarica: su questo computer un file non si può chiamare così.',
      ].join('\n'),
    );
  });
});

describe('Questions of a server', () => {
  async function asked(about: QuestionAbout) {
    const user = await open();
    engine.answer('network.read', () => ({ ...activity, question: { id: 7, about } }));
    await fetch(user);
    const dialog = await screen.findByRole('dialog');
    return { user, dialog };
  }
  /** Il server ha avuto la sua risposta. */
  const answered = async () => {
    await waitFor(() => expect(sent('network.answer')).toHaveLength(1));
    engine.answer('network.read', () => activity);
    return sent('network.answer')[0]?.input;
  };

  it('asks name and password once', async () => {
    const { user, dialog } = await asked({
      kind: 'account',
      server: 'gitlab.example.com',
      user: null,
      canBeKept: true,
      isExposed: true,
    });
    within(dialog).getByText(/La connessione non è cifrata/);
    within(dialog).getByRole('heading', {
      name: 'gitlab.example.com ti chiede di farti riconoscere',
    });
    await user.type(within(dialog).getByLabelText('Nome utente'), 'giulia');
    await user.type(within(dialog).getByLabelText('Password o token personale'), ' secret ');
    await user.click(within(dialog).getByLabelText('Ricorda nel portachiavi del PC'));
    await user.click(within(dialog).getByRole('button', { name: 'Accedi' }));
    expect(await answered()).toMatchObject({
      question: 7,
      answer: { kind: 'account', user: 'giulia', password: ' secret ', isKept: false },
    });
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('tells the server when the user does not want to answer', async () => {
    const { user, dialog } = await asked({
      kind: 'unknown_server',
      server: 'example.com (203.0.113.7)',
      fingerprint: 'SHA256:abc',
    });
    within(dialog).getByText('SHA256:abc');
    await user.click(within(dialog).getByRole('button', { name: 'Non collegarti' }));
    expect(await answered()).toMatchObject({ answer: { kind: 'refused' } });
  });

  it('takes the question away when nobody waits for the answer any more', async () => {
    const { dialog } = await asked({ kind: 'other', text: 'Verification code:' });
    within(dialog).getByText('Verification code:');
    engine.answer('network.read', () => activity);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    finish();
    await screen.findByText('Scaricato: branch e file non sono cambiati.');
  });
});
