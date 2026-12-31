import { beforeEach, describe, expect, it } from 'vitest';
import type { ConflictPart } from '../generated/api';
import { type Draft, EMPTY_DRAFT, toggleSide, write } from './draft';
import { createDraftActions, createDraftsStore, type DraftActions } from './drafts';

const parts: readonly ConflictPart[] = [
  { kind: 'clash', ours: ['o\n'], theirs: ['t\n'], base: null },
];
const typed = (text: string) => (draft: Draft) =>
  write(draft, 0, parts[0] as ConflictPart, text, 'lf');

let store = createDraftsStore();
let actions: DraftActions;
beforeEach(() => {
  store = createDraftsStore();
  actions = createDraftActions(store, 'a.ts', parts);
});

const now = () => store.getState().get('a.ts')?.now;

describe('drafts', () => {
  it('go back and forth among the choices', () => {
    const [clash] = parts;
    actions.change((draft) =>
      clash?.kind === 'clash' ? toggleSide(draft, 0, clash, 'ours') : draft,
    );
    const chosen = now();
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
    const first = now();
    actions.change(typed('ab\n'), { part: 0, at: 400, lines: 2 });
    actions.change(typed('ab\nc'), { part: 0, at: 500, lines: 2 });
    const second = now();
    actions.change(typed('ab\ncd'), { part: 0, at: 2000, lines: 2 });
    expect(actions.undo()).toBe(second);
    expect(actions.undo()).toBe(first);
    expect(actions.undo()).toBe(EMPTY_DRAFT);
  });

  it('are found again for the same versions, and only for those', () => {
    actions.change(typed('mine'));
    const same = createDraftActions(store, 'a.ts', structuredClone(parts));
    expect(same.undo()).toBe(EMPTY_DRAFT);
    same.redo();
    const others = createDraftActions(store, 'a.ts', [{ kind: 'same', lines: ['x\n'] }]);
    expect(others.undo()).toBeNull();
  });
});
