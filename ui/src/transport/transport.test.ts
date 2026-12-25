import { describe, expect, it } from 'vitest';
import type { AppError, Repository } from '../generated/api';
import { type RawAnswer, transportOver } from './transport';

const repository: Repository = {
  id: '/work/talea',
  name: 'talea',
  layout: {
    kind: 'work_tree',
    workTree: '/work/talea',
    gitDir: '/work/talea/.git',
    commonDir: '/work/talea/.git',
  },
};
const error: AppError = { code: 'repository_not_found', detail: 'nothing here', requestId: 'a-1' };

function open(answer: () => Promise<RawAnswer>) {
  return transportOver(answer).call('repo.open', { path: '/work/talea' });
}

describe('transport', () => {
  it('delivers an answer with the expected shape', async () => {
    const result = await open(async () => ({ succeeded: true, content: repository }));
    expect(result).toEqual({ ok: true, value: repository });
  });

  it('delivers the error described by the engine', async () => {
    const result = await open(async () => ({ succeeded: false, content: error }));
    expect(result).toEqual({ ok: false, failure: { kind: 'engine', error } });
  });

  it.each([
    ['a success without required fields', true, { id: '/work/talea' }],
    [
      'a success with a layout from another version',
      true,
      { ...repository, layout: { kind: 'x' } },
    ],
    ['an error without a known code', false, { ...error, code: 'from_the_future' }],
    ['an error page of another program', false, '<html>Not found</html>'],
    ['an empty answer', true, null],
  ])('refuses %s', async (_description, succeeded, content) => {
    const result = await open(async () => ({ succeeded, content }));
    expect(result).toMatchObject({ ok: false, failure: { kind: 'unexpected_answer' } });
  });

  it('reports an engine that cannot be reached', async () => {
    const result = await open(async () => {
      throw new TypeError('Failed to fetch');
    });
    expect(result).toMatchObject({ ok: false, failure: { kind: 'unreachable' } });
  });
});
