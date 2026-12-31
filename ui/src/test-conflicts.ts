import { screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { act } from 'react';
import type { ConflictContent, WorkTreeStatus } from './generated/api';
import type { TestEngine } from './test-engine';
import { cleanStatus, commitId } from './test-samples';
import { detailsPanel, openRepository } from './test-screen';

type TextContent = Extract<ConflictContent, { kind: 'text' }>;
type WholeContent = Extract<ConflictContent, { kind: 'whole' }>;

/** Unione ferma su due file: da comporre, ed eliminato da una parte. */
export const conflictStatus: WorkTreeStatus = {
  ...cleanStatus,
  paused: { kind: 'merge', from: 'topic', commit: commitId('c') },
  conflicted: [
    { path: 'src/a.ts', conflict: 'both_modified' },
    { path: 'src/b.ts', conflict: 'deleted_by_them' },
  ],
};

/** La stessa, dopo aver salvato il primo file. */
export const savedStatus: WorkTreeStatus = {
  ...conflictStatus,
  conflicted: conflictStatus.conflicted.slice(1),
  resolved: [{ path: 'src/a.ts', resolution: 'edited' }],
};

export const textContent: TextContent = {
  kind: 'text',
  parts: [
    { kind: 'same', lines: ['first\n'] },
    { kind: 'clash', ours: ['mine 1\n', 'mine 2\n'], theirs: ['yours\n'], base: ['before\n'] },
    { kind: 'joined', from: 'theirs', lines: ['joined\n'], other: ['old\n'] },
    { kind: 'clash', ours: [], theirs: ['added\n'], base: ['gone\n'] },
    { kind: 'same', lines: ['last\n'] },
  ],
  encoding: 'utf-8',
  lineEnding: 'lf',
  isWrittenByHand: false,
  version: 'v1',
  source: 's1',
};

/** Con uno scontro solo. */
export const shortContent: TextContent = {
  ...textContent,
  parts: [...textContent.parts.slice(0, 2), ...textContent.parts.slice(-1)],
};

export const removedContent: WholeContent = {
  kind: 'whole',
  reason: 'removed',
  conflict: 'deleted_by_them',
  isWrittenByHand: false,
};

const REGION = { name: 'Editor dei conflitti' };

/** Apre un file dall'elenco dei conflitti. */
export async function openConflict(user: UserEvent, name = 'src/a.ts'): Promise<void> {
  await screen.findByRole('complementary', { name: 'Dettaglio' });
  await user.click(await detailsPanel().findByTitle(new RegExp(`: ${name}$`)));
  await screen.findByRole('region', REGION);
}

/** Apre il repository, e il primo file in conflitto. */
export async function openFirstConflict(engine: TestEngine): Promise<UserEvent> {
  const user = await openRepository(engine);
  await openConflict(user);
  return user;
}

export const editor = () => within(screen.getByRole('region', REGION));

/** File che si sta componendo. */
export const openedFile = () =>
  screen.queryByRole('region', REGION)?.querySelector('h1')?.title ?? null;

export const saveButton = () =>
  editor().getByRole('button', { name: 'Salva e segna come risolto' });

export const takeAll = (from: string) =>
  editor().getByRole('button', { name: `Prendi tutto da ${from}` });

/** Casella di una parte: due per ogni scontro. */
export function box(index: number): HTMLInputElement {
  const boxes = editor().getAllByRole<HTMLInputElement>('checkbox', { name: /queste righe$/ });
  return boxes[index] as HTMLInputElement;
}

/** Riga di una delle due versioni, dove si scontrano. */
export const line = (text: string) =>
  editor().getByRole('button', { name: new RegExp(`${text}$`) });

export const result = (name: string) => editor().getByLabelText<HTMLTextAreaElement>(name);

export const resultOfClash = (number = 1) => result(`Risultato dello scontro ${number}`);

export const whenComposing = () => waitFor(() => resultOfClash());

/** Ciò che è stato chiesto al motore per ultimo con questa operazione. */
export const sentTo = (engine: TestEngine, name: string) =>
  engine.calls.findLast((call) => call.name === name)?.input;

export const countOf = (engine: TestEngine, name: string) =>
  engine.calls.filter((call) => call.name === name).length;

/** Lascia arrivare ciò che è già stato chiesto al motore. */
export const settle = () => act(() => new Promise((done) => setTimeout(done, 50)));

/** Qualcosa è cambiato nella cartella. */
export async function refresh(engine: TestEngine): Promise<void> {
  engine.announce({ references: false, files: true });
  await settle();
}
