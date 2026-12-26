import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { FileChange, Program, WorkTreeStatus } from '../generated/api';
import { LanguageProvider } from '../i18n/language';
import { cleanStatus, startEngine, type TestEngine } from '../test-engine';
import { Workspace } from '../workspace/Workspace';

const modified = (path: string): FileChange => ({ path, change: { kind: 'modified' } });
const status: WorkTreeStatus = {
  ...cleanStatus,
  staged: [{ path: 'new.txt', change: { kind: 'renamed', from: 'old.txt' } }],
  unstaged: [modified('src/main.rs')],
  untracked: ['inner/', 'notes.txt'],
};
const nothingStaged: WorkTreeStatus = { ...status, staged: [] };

let engine: TestEngine;
beforeEach(() => {
  engine = startEngine();
  engine.answer('repo.status', () => status);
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
  await screen.findByRole('heading', { name: 'Modifiche locali' });
  return user;
}

/** Ciò che è stato chiesto al motore, dalla chiamata più recente. */
function sent(name: string): unknown {
  return engine.calls.findLast((call) => call.name === name)?.input;
}

const button = (name: string | RegExp) => screen.getByRole('button', { name, hidden: true });
const subject = () => screen.getByRole<HTMLInputElement>('textbox', { name: 'Titolo del commit' });

describe('Files', () => {
  it('stages and unstages, one by one or all together', async () => {
    const user = await open();
    await user.click(button('Metti in stage: notes.txt'));
    expect(sent('stage.files')).toMatchObject({ files: ['notes.txt'] });
    // Un repository dentro questo entra in stage solo se lo si sceglie.
    await user.click(button('Tutto in stage'));
    expect(sent('stage.files')).toMatchObject({ files: ['notes.txt', 'src/main.rs'] });
    await user.click(button('Metti in stage: inner/'));
    expect(sent('stage.files')).toMatchObject({ files: ['inner/'] });
    await user.click(button('Togli tutto'));
    expect(sent('unstage.files')).toMatchObject({ files: ['old.txt', 'new.txt'] });
  });

  it('discards only after a confirmation, and proposes to go back', async () => {
    const user = await open();
    await user.click(button('Scarta le modifiche: src/main.rs'));
    let question = screen.getByRole('dialog', { name: 'Scartare le modifiche a main.rs?' });
    await user.click(within(question).getByRole('button', { name: 'Tienile' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(sent('discard.files')).toBeUndefined();

    await user.click(button('Scarta le modifiche: src/main.rs'));
    question = screen.getByRole('dialog');
    await user.click(within(question).getByRole('button', { name: 'Scarta' }));
    expect(sent('discard.files')).toMatchObject({ files: ['src/main.rs'] });
    const notice = await screen.findByText('Modifiche scartate');
    await user.click(within(notice).getByRole('button', { name: 'Annulla' }));
    expect(sent('undo.last')).toBeDefined();
  });

  it('counts each file once when everything is discarded', async () => {
    engine.answer('repo.status', () => ({ ...status, staged: [modified('src/main.rs')] }));
    const user = await open();
    await user.click(button('Scarta tutto'));
    const question = screen.getByRole('dialog', { name: 'Scartare tutte le modifiche locali?' });
    expect(question.textContent).toContain('2 file tornano');
    await user.click(within(question).getByRole('button', { name: 'Scarta tutto' }));
    expect(sent('discard.all')).toBeDefined();
  });

  it('explains why a file could not be changed', async () => {
    engine.refuse('stage.files', 'file_not_writable');
    const user = await open();
    await user.click(button('Metti in stage: notes.txt'));
    expect((await screen.findByRole('alert')).textContent).toContain(
      'aperto in un altro programma',
    );
    await user.click(button('Chiudi'));
    expect(screen.queryByRole('alert')).toBeNull();
  });
});

describe('Commit', () => {
  it('records what is staged, with title and description', async () => {
    const user = await open();
    expect(button(/^Commit di 1 file/)).toHaveProperty('disabled', true);
    await user.type(subject(), 'Subject');
    await user.type(screen.getByRole('textbox', { name: 'Descrizione del commit' }), 'Why');
    await user.keyboard('{Control>}{Enter}{/Control}');
    expect(sent('commit.create')).toMatchObject({ message: 'Subject\n\nWhy', files: [] });
    await screen.findByText('Commit creato');
    expect(subject().value).toBe('');
  });

  it('takes everything when nothing is staged', async () => {
    engine.answer('repo.status', () => nothingStaged);
    const user = await open();
    await user.type(subject(), 'All');
    await user.click(button(/^Commit di tutto/));
    expect(sent('commit.create')).toMatchObject({ files: ['notes.txt', 'src/main.rs'] });
  });

  it('shows what a hook said, and keeps the message', async () => {
    engine.answer('commit.create', () => ({ kind: 'refused', output: '<b>2 errors</b>' }));
    const user = await open();
    await user.type(subject(), 'Refused{Enter}');
    const refusal = await screen.findByRole('alert');
    expect(refusal.textContent).toBe('Un hook ha rifiutato il commit:<b>2 errors</b>');
    expect(subject().value).toBe('Refused');
  });

  it('can be interrupted while a hook is working', async () => {
    const stopped = new Promise<void>((resolve) => {
      engine.answer('commit.interrupt', () => {
        resolve();
        return null;
      });
    });
    engine.refuse('commit.create', 'change_interrupted', stopped);
    const user = await open();
    await user.type(subject(), 'Slow{Enter}');
    expect(subject().readOnly).toBe(true);
    await user.click(button('Interrompi'));
    await screen.findByText('Commit interrotto: non è cambiato nulla');
    expect(subject().value).toBe('Slow');
    expect(subject().readOnly).toBe(false);
  });

  it('changes the last commit and gives back the previous text', async () => {
    const user = await open();
    await user.type(subject(), 'Next');
    await user.click(screen.getByRole('checkbox', { name: 'Modifica l’ultimo commit' }));
    await waitFor(() => expect(subject().value).toBe('Second commit'));
    await user.click(screen.getByRole('checkbox', { name: 'Modifica l’ultimo commit' }));
    expect(subject().value).toBe('Next');

    await user.click(screen.getByRole('checkbox', { name: 'Modifica l’ultimo commit' }));
    await user.type(subject(), '!{Enter}');
    expect(sent('commit.amend')).toMatchObject({ message: 'Second commit!' });
    await screen.findByText('Ultimo commit modificato');
  });

  it('asks before changing a commit that was already pushed', async () => {
    engine.answer('refs.distances', () => [{ branch: 'main', ahead: 0, behind: 0 }]);
    const user = await open();
    await user.click(screen.getByRole('checkbox', { name: 'Modifica l’ultimo commit' }));
    await waitFor(() => expect(subject().value).toBe('Second commit'));
    await user.click(button(/^Modifica l’ultimo commit/));
    const question = screen.getByRole('dialog', { name: 'Modificare un commit già inviato?' });
    expect(question.textContent).toContain('è già in origin/main');
    expect(sent('commit.amend')).toBeUndefined();
    await user.click(within(question).getByRole('button', { name: 'Modificalo lo stesso' }));
    expect(sent('commit.amend')).toBeDefined();
  });

  it('asks who is the author when git does not know, then goes on', async () => {
    engine.refuse('commit.create', 'identity_unknown');
    engine.answer('identity.read', () => ({ name: 'Zoë', email: null }));
    const user = await open();
    await user.type(subject(), 'Signed{Enter}');
    const question = await screen.findByRole('dialog', { name: 'Con quale nome firmi i commit?' });
    expect(within(question).getByLabelText<HTMLInputElement>('Nome').value).toBe('Zoë');
    await user.type(within(question).getByLabelText('Email'), 'zoe@example.com');
    engine.answer('commit.create', () => ({ kind: 'created', commit: 'c'.repeat(40) }));
    await user.click(within(question).getByRole('button', { name: 'Salva e crea il commit' }));
    expect(sent('identity.save')).toMatchObject({
      identity: { name: 'Zoë', email: 'zoe@example.com' },
      scope: 'everywhere',
    });
    await screen.findByText('Commit creato');
  });

  it('gives the message back when the commit is undone', async () => {
    engine.answer('undo.next', () => ({ kind: 'commit', subject: 'Old' }));
    const change = { kind: 'commit', subject: 'Old' } as const;
    engine.answer('undo.last', () => ({ change, message: 'Old\n\nBody' }));
    const user = await open();
    const undo = await screen.findByTitle('Annulla: commit «Old»');
    undo.focus();
    await user.keyboard('{Control>}z{/Control}');
    await screen.findByText('Annullato: commit «Old»');
    expect(subject().value).toBe('Old');
    expect(screen.getByRole<HTMLTextAreaElement>('textbox', { name: /Descrizione/ }).value).toBe(
      'Body',
    );
  });
});

describe('Trust', () => {
  const hook: Program = {
    kind: 'program',
    origin: 'hooks/pre-commit',
    command: '.husky/pre-commit',
    version: 'a1',
    isFromRepository: true,
  };
  const installed: Program = {
    ...hook,
    origin: 'filter.lfs.clean',
    command: 'git-lfs',
    version: null,
    isFromRepository: false,
  };

  it('is asked before the first change, then the change goes on', async () => {
    let isTrusted = false;
    engine.refuse('stage.files', 'programs_not_trusted');
    engine.answer('repo.programs', () => ({
      isTrusted,
      usesFilters: false,
      programs: [hook, installed],
    }));
    engine.answer('repo.trust', () => {
      isTrusted = true;
      engine.answer('stage.files', () => null);
      return null;
    });
    const user = await open();
    await user.click(button('Metti in stage: notes.txt'));
    const question = await screen.findByRole('dialog', { name: 'Ti fidi di questo repository?' });
    expect(question.textContent).toContain('Prima di ogni commit.husky/pre-commit');
    // Un Invio premuto per altro non deve bastare a fidarsi.
    expect(document.activeElement?.textContent).toBe('Non modificare');
    expect(question.textContent).not.toContain('git-lfs');
    await user.click(within(question).getByRole('button', { name: 'Mi fido, procedi' }));
    expect(sent('repo.trust')).toMatchObject({ programs: [hook, installed] });
    const staged = engine.calls.filter(({ name }) => name === 'stage.files');
    await waitFor(() => expect(staged).toHaveLength(2));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('can be denied without any error', async () => {
    engine.refuse('stage.files', 'programs_not_trusted');
    engine.answer('repo.programs', () => ({
      isTrusted: false,
      usesFilters: false,
      programs: [hook],
    }));
    const user = await open();
    await user.click(button('Metti in stage: notes.txt'));
    await user.click(await screen.findByRole('button', { name: 'Non modificare' }));
    expect(sent('repo.trust')).toBeUndefined();
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('shows the settings that can start something, whatever their name is', async () => {
    engine.refuse('stage.files', 'programs_not_trusted');
    const setting = (origin: string, command: string): Program => ({
      ...hook,
      kind: 'setting',
      origin,
      command,
      version: null,
    });
    const programs = [
      setting('includeif.onbranch:topic.path', 'more.config'),
      { ...hook, origin: 'hooks/constructor', command: '.git/hooks/constructor' },
    ];
    engine.answer('repo.programs', () => ({ isTrusted: false, usesFilters: false, programs }));
    const user = await open();
    await user.click(button('Metti in stage: notes.txt'));
    const question = await screen.findByRole('dialog', { name: 'Ti fidi di questo repository?' });
    expect(within(question).getByText('includeif.onbranch:topic.path')).toBeDefined();
    expect(within(question).getByText('more.config')).toBeDefined();
    expect(within(question).getByText('hooks/constructor')).toBeDefined();
    const titles = within(question).getAllByRole('heading', { level: 3 });
    expect(titles.map(({ textContent }) => textContent)).toEqual([
      'Programmi che può avviare',
      'Impostazioni che possono avviarne altri, o farlo lavorare altrove',
    ]);
  });

  it('is asked again when the programs change before the answer', async () => {
    let command = 'seen';
    engine.refuse('stage.files', 'programs_not_trusted');
    engine.answer('repo.programs', () => ({
      isTrusted: false,
      usesFilters: false,
      programs: [{ ...hook, command }],
    }));
    engine.refuse('repo.trust', 'programs_changed');
    const user = await open();
    await user.click(button('Metti in stage: notes.txt'));
    const trust = await screen.findByRole('button', { name: 'Mi fido, procedi' });
    command = 'swapped';
    await user.click(trust);
    await screen.findByText('Nel frattempo sono cambiati: ricontrollali prima di decidere.');
    expect(screen.getByRole('dialog').textContent).toContain('swapped');
  });
});
