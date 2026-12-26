import { describe, expect, it } from 'vitest';
import type { LoggedCommand } from '../generated/api';
import { actionsOf, textOf, withNews } from './command-log';

function command(id: number, changes: Partial<LoggedCommand> = {}): LoggedCommand {
  return {
    id,
    operation: 'merge.start',
    request: 'a-1',
    startedAt: 0,
    arguments: ['merge', 'topic'],
    files: [],
    fileCount: 0,
    hasInput: false,
    isChange: true,
    ending: null,
    ...changes,
  };
}

const ENDED = {
  elapsedMs: 12,
  outcome: { kind: 'exited', code: 0 },
  answer: '',
} as const;

describe('the command log', () => {
  it('replaces a running command when it ends', () => {
    const ended = command(1, { ending: ENDED });
    expect(withNews([command(1), command(2)], [ended, command(3)])).toEqual([
      ended,
      command(2),
      command(3),
    ]);
  });

  it('forgets the oldest commands', () => {
    const many = Array.from({ length: 1000 }, (_, index) => command(index));
    const kept = withNews(many, [command(1000)]);
    expect([kept.length, kept[0]?.id, kept.at(-1)?.id]).toEqual([1000, 1, 1000]);
  });

  it('gathers the commands of an action, even if others ran in between', () => {
    const reading = { operation: 'repo.status', request: 'a-2', isChange: false };
    const commands = [
      command(1),
      command(2, reading),
      command(3, { isChange: false }),
      command(4),
      command(5, { operation: null, request: null, isChange: false }),
    ];
    const ids = (shown: 'all' | 'changes') =>
      actionsOf(commands, shown).map((action) => action.commands.map(({ id }) => id));
    expect(ids('all')).toEqual([[1, 3, 4], [2], [5]]);
    expect(ids('changes')).toEqual([[1, 4]]);
  });

  it('writes a command as in a terminal', () => {
    const words = ['restore', '--quiet'];
    const text = textOf(command(1, { arguments: words, files: ['a.txt', 'my notes.txt'] }));
    expect(text).toBe('git restore --quiet -- a.txt "my notes.txt"');
    expect(textOf(command(1))).toBe('git merge topic');
  });
});
