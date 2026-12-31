import { beforeEach, describe, expect, it } from 'vitest';
import type { ConflictPart } from '../generated/api';
import { type Clash, type Draft, EMPTY_DRAFT, toggleSide, write } from './draft';
import { createDraftActions, createDraftsStore, type DraftActions } from './drafts';

const clash: Clash = { kind: 'clash', ours: ['o\n'], theirs: ['t\n'], base: null };
const parts: readonly ConflictPart[] = [clash];
const typed = (text: string) => (draft: Draft) => write(draft, 0, clash, text, 'lf');

let drafts = createDraftsStore();
let actions: DraftActions;
beforeEach(() => {
  drafts = createDraftsStore();
  drafts.open('a.ts', 's1', parts);
  actions = createDraftActions(drafts, 'a.ts', 's1');
});

describe('drafts', () => {
  it('go back and forth among the choices', () => {
    actions.change((draft) => toggleSide(draft, 0, clash, 'ours'));
    const chosen = actions.read();
    actions.change(typed('mine'));
    expect(actions.undo()).toBe(chosen);
    expect(actions.undo()).toBe(EMPTY_DRAFT);
    expect(actions.undo()).toBeNull();
    expect(actions.redo()).toBe(chosen);
    actions.change(() => EMPTY_DRAFT);
    expect(actions.redo()).toBeNull();
  });

  it('take back together what was typed without a pause, line by line', () => {
    actions.change(typed('a'), { part: 0, at: 100, lines: 1 });
    actions.change(typed('ab'), { part: 0, at: 300, lines: 1 });
    const first = actions.read();
    actions.change(typed('ab\n'), { part: 0, at: 400, lines: 2 });
    actions.change(typed('ab\nc'), { part: 0, at: 500, lines: 2 });
    const second = actions.read();
    actions.change(typed('ab\ncd'), { part: 0, at: 2000, lines: 2 });
    expect(actions.undo()).toBe(second);
    expect(actions.undo()).toBe(first);
    expect(actions.undo()).toBe(EMPTY_DRAFT);
  });

  it('are found again for the same versions, however they are divided', () => {
    actions.change(typed('mine'));
    const mine = actions.read();
    const divided: readonly ConflictPart[] = [{ kind: 'same', lines: ['x\n'] }, clash];
    expect(drafts.open('a.ts', 's1', divided)).toBe(parts);
    // Con altre si ricomincia, ma se tornano quelle di prima torna anche la bozza.
    expect(drafts.open('a.ts', 's2', divided)).toBe(divided);
    expect(createDraftActions(drafts, 'a.ts', 's2').undo()).toBeNull();
    drafts.open('a.ts', 's1', parts);
    expect(createDraftActions(drafts, 'a.ts', 's1').read()).toBe(mine);
  });

  it('of versions seen long ago are left behind', () => {
    actions.change(typed('mine'));
    for (const source of ['s2', 's3', 's4', 's5', 's6']) {
      drafts.open('a.ts', source, parts);
    }
    expect(drafts.state.getState().get('a.ts')).toHaveLength(5);
    expect(actions.read()).toBe(EMPTY_DRAFT);
    // Chi aveva ancora aperta quella bozza non ne crea un'altra.
    actions.change(typed('late'));
    expect(actions.read()).toBe(EMPTY_DRAFT);
  });

  it('tell what is not saved yet', () => {
    const unsaved = [{ path: 'a.ts', source: 's1' }];
    expect(drafts.unsaved()).toEqual([]);
    actions.change(typed('mine'));
    expect(drafts.unsaved()).toEqual(unsaved);
    const sent = actions.read();
    // Mentre si salva si può continuare a scrivere.
    actions.change(typed('mine and more'));
    drafts.settle('a.ts', sent);
    expect(drafts.unsaved()).toEqual(unsaved);
    actions.undo();
    expect(drafts.unsaved()).toEqual([]);
    actions.change(typed('again'));
    // Il file è stato risolto in un altro modo.
    drafts.settle('a.ts');
    expect(drafts.unsaved()).toEqual([]);
    actions.change(() => EMPTY_DRAFT);
    expect(drafts.unsaved()).toEqual([]);
  });

  it('wait for who is saving before telling what is missing', async () => {
    actions.change(typed('mine'));
    let end = () => {};
    const saving = drafts.track(async () => {
      await new Promise<void>((done) => {
        end = done;
      });
      drafts.settle('a.ts');
      return 'saved';
    });
    const failing = drafts.track(() => Promise.reject(new Error('refused')));
    const waited = drafts.whenTracked().then(() => drafts.unsaved());
    end();
    expect(await waited).toEqual([]);
    expect(await saving).toBe('saved');
    await expect(failing).rejects.toThrow('refused');
  });
});
